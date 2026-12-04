//! Checked transport for the named EmbeddedConnector call. No CAD semantics.
use std::ops::Range;

pub const NAME_MAX: u32 = 64;
pub const INPUT_MAX: u32 = 4096;
pub const OUTPUT_MIN: u32 = 4096;
pub const OUTPUT_MAX: u32 = 65536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryError { Quota, Range, Name }

#[derive(Debug)]
pub struct Call<'a> {
    pub name: &'a str,
    pub args: &'a [u8],
    pub output: Range<usize>,
}

/// Check every guest range before any native call. Command names are exact,
/// not normalized; authorization and JSON validation remain host policy.
pub fn read_call(memory:&[u8],name:u32,name_len:u32,input:u32,len:u32,out:u32,cap:u32)
    ->Result<Call<'_>,BoundaryError>{
    if name_len==0||name_len>NAME_MAX||len==0||len>INPUT_MAX||cap<OUTPUT_MIN||cap>OUTPUT_MAX{
        return Err(BoundaryError::Quota);
    }
    let n=range(name,name_len,memory.len()).ok_or(BoundaryError::Range)?;
    let a=range(input,len,memory.len()).ok_or(BoundaryError::Range)?;
    let output=range(out,cap,memory.len()).ok_or(BoundaryError::Range)?;
    if overlaps(&n,&a)||overlaps(&n,&output)||overlaps(&a,&output){return Err(BoundaryError::Range);}
    let name=std::str::from_utf8(&memory[n]).map_err(|_|BoundaryError::Name)?;
    if !name.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'.'|b'_'|b'-')){
        return Err(BoundaryError::Name);
    }
    Ok(Call{name,args:&memory[a],output})
}

fn range(ptr:u32,len:u32,size:usize)->Option<Range<usize>>{
    let start=ptr as usize;
    let end=ptr.checked_add(len)? as usize;
    (end<=size).then_some(start..end)
}

fn overlaps(a:&Range<usize>,b:&Range<usize>)->bool{a.start<b.end&&b.start<a.end}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_names_and_bytes_without_operation_dispatch(){
        let mut memory=vec![0;8192];
        memory[..12].copy_from_slice(b"solid.sphere");
        memory[64..66].copy_from_slice(b"{}");
        let call=read_call(&memory,0,12,64,2,128,4096).unwrap();
        assert_eq!(call.name,"solid.sphere");
        assert_eq!(call.args,b"{}");
        assert_eq!(call.output,128..4224);
        memory[..12].copy_from_slice(b"future.shape");
        assert_eq!(read_call(&memory,0,12,64,2,128,4096).unwrap().name,"future.shape");
    }
    #[test]
    fn rejects_bad_names_ranges_and_quotas(){
        let mut memory=vec![0;8192];
        memory[..12].copy_from_slice(b"solid.sphere");
        memory[64..66].copy_from_slice(b"{}");
        for (name,nlen,input,len,out,cap,expected) in [
            (0,0,64,2,128,4096,BoundaryError::Quota),
            (0,65,64,2,128,4096,BoundaryError::Quota),
            (u32::MAX,2,64,2,128,4096,BoundaryError::Range),
            (8191,2,64,2,128,4096,BoundaryError::Range),
            (0,12,8,2,128,4096,BoundaryError::Range),
            (0,12,64,2,4,4096,BoundaryError::Range),
            (0,12,64,2,65,4096,BoundaryError::Range),
            (0,12,64,2,128,4095,BoundaryError::Quota),
        ]{assert_eq!(read_call(&memory,name,nlen,input,len,out,cap).unwrap_err(),expected);}
        memory[0]=255;
        assert_eq!(read_call(&memory,0,12,64,2,128,4096).unwrap_err(),BoundaryError::Name);
        memory[0]=b'S';
        assert_eq!(read_call(&memory,0,12,64,2,128,4096).unwrap_err(),BoundaryError::Name);
    }
}
