use crate::ast::*;
use std::collections::BTreeMap;
pub fn literal(text:&str,sp:Span)->Result<(usize,Option<u128>,String)> {
    let clean=text.replace('_',"");
    if let Some((w,tail))=clean.split_once('\'') {
        let t=tail.to_ascii_lowercase();
        if w.is_empty()&&(t=="x"||t=="z"){return Err(Diagnostic::new("LITERAL",sp,"use explicitly sized X/Z for data; 'x is only an FSM default"))}
        let width=w.parse::<usize>().map_err(|_|Diagnostic::new("LITERAL",sp,"literal requires a bit width"))?;
        if !(1..=1024).contains(&width){return Err(Diagnostic::new("WIDTH",sp,"literal width must be 1..1024"))}
        let mut chars=t.chars();let base=match chars.next(){Some('b')=>2,Some('o')=>8,Some('d')=>10,Some('h')=>16,_=>return Err(Diagnostic::new("LITERAL",sp,"unknown literal radix"))};
        let digits=chars.as_str();
        if digits.is_empty()||!digits.chars().all(|c|c=='x'||c=='z'||c.is_digit(base)){return Err(Diagnostic::new("LITERAL",sp,"invalid digits"))}
        if base == 10 && digits.len() > 1 && (digits.contains('x') || digits.contains('z')) {
            return Err(Diagnostic::new("LITERAL", sp, "decimal X/Z must stand alone"));
        }
        let value=if digits.contains('x')||digits.contains('z'){None}else{Some(u128::from_str_radix(digits,base).map_err(|_|Diagnostic::new("CONST",sp,"numeric literal exceeds 128-bit compiler limit"))?)};
        if let Some(v)=value{if width<128&&v>=(1u128<<width){return Err(Diagnostic::new("LITERAL_WIDTH",sp,"literal value does not fit its width"))}}
        Ok((width,value,clean))
    }else{
        let v=clean.parse::<u128>().map_err(|_|Diagnostic::new("LITERAL",sp,"invalid unsigned decimal literal"))?;
        if v>u32::MAX as u128{return Err(Diagnostic::new("LITERAL_WIDTH",sp,"unsized literal exceeds 32-bit limit; supply an explicit width"))}Ok((32,Some(v),format!("32'd{v}")))
    }
}
pub fn evaluate(x:&Expr,values:&BTreeMap<String,u128>)->Result<u128>{
    let err=||Diagnostic::new("CONST",x.span,"expected known unsigned constant expression");
    use ExprKind::*;
    match &x.k {
        Lit(t)=>literal(t,x.span)?.1.ok_or_else(err),
        Id(n)=>values.get(n).copied().ok_or_else(err),
        Group(y)=>evaluate(y,values),
        Call(n,a) if n=="$clog2"&&a.len()==1=>{let v=evaluate(&a[0],values)?;Ok(if v<=1{0}else{128-(v-1).leading_zeros() as u128})}
        Unary(op,y)=>{let v=evaluate(y,values)?;match op.as_str() {"+"=>Ok(v),"!"=>Ok((v==0) as u128),"~"=>Ok(!v),"-"=>0u128.checked_sub(v).ok_or_else(err),_=>Err(err())}}
        Binary(op,a,b)=>{let l=evaluate(a,values)?;let r=evaluate(b,values)?;match op.as_str(){
            "+"=>l.checked_add(r),"-"=>l.checked_sub(r),"*"=>l.checked_mul(r),"/"=>l.checked_div(r),"%"=>l.checked_rem(r),
            "<<"=>if r<128{l.checked_shl(r as u32)}else{None},">>"=>if r<128{l.checked_shr(r as u32)}else{None},
            "&"=>Some(l&r),"|"=>Some(l|r),"^"=>Some(l^r),"=="=>Some((l==r) as u128),"!="=>Some((l!=r) as u128),
            "<"=>Some((l<r) as u128),">"=>Some((l>r) as u128),"<="=>Some((l<=r) as u128),">="=>Some((l>=r) as u128),
            "&&"=>Some((l!=0&&r!=0) as u128),"||"=>Some((l!=0||r!=0) as u128),_=>None
        }.ok_or_else(err)}
        Ternary(c,t,f)=>if evaluate(c,values)?!=0{evaluate(t,values)}else{evaluate(f,values)},
        _=>Err(err())
    }
}
