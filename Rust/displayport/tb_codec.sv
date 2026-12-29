module tb_codec;
reg clk=0,rd;
reg [8:0] s;
reg [9:0] c;
wire [8:0] decoded;
wire [9:0] encoded;
wire bad_k,ce,de,er,dr;
dp_encode tx(clk,s,rd,encoded,er,bad_k);
dp_decode rx(clk,c,rd,decoded,dr,ce,de);
integer i,j,k,ones,n=0,unique_codes=0;
reg [1:0] valid[0:1023];
reg [8:0] symbols[0:1023];
reg legal;
`ifdef PARRETTO
wire [9:0] ref_code;
prt_dptx_8b10b_enc #(.P_LANES(1),.P_SPL(1)) up_tx(clk,{1'b1,rd,s},ref_code);
prt_dprx_8b10b_dec #(.P_LANES(1),.P_SPL(2)) up_rx(clk,{2{c}},,);
`endif
initial begin
    for(i=0;i<1024;i=i+1) valid[i]=0;
    for(j=0;j<2;j=j+1) for(i=0;i<512;i=i+1) begin
        s=i; rd=j;
        #1 clk=1; #1 clk=0; #1 clk=1; #1 clk=0;
        legal = !s[8] || s[4:0]==28 || s[7:0]==247 || s[7:0]==251 || s[7:0]==253 || s[7:0]==254;
        if(bad_k!==!legal) $fatal(1,"bad K flag %x",s);
        if(legal) begin
            if(^encoded===1'bx) $fatal;
            if(valid[encoded][j] || (valid[encoded] && symbols[encoded]!=s)) $fatal;
            if(!valid[encoded]) unique_codes=unique_codes+1;
            valid[encoded][j]=1; symbols[encoded]=s;
            ones=$countones(encoded);
            if((ones!=5 && ones!=(rd?4:6)) || er!==(rd^(ones!=5))) $fatal(1,"RD");
            if(s==9'h1bc && encoded!==(rd?10'h283:10'h17c)) $fatal(1,"comma");
`ifdef PARRETTO
            if(encoded!==ref_code || up_rx.dec(encoded)!==s)
                $fatal(1,"upstream symbol=%h rd=%b our=%h their=%h decoded=%h",s,rd,encoded,ref_code,up_rx.dec(encoded));
`endif
            n=n+1;
        end
    end
    for(j=0;j<2;j=j+1) for(i=0;i<1024;i=i+1) begin
        c=i; rd=j; #1;
        if(ce!==(valid[i]==0) || de!==((valid[i]!=0)&&!valid[i][j])) $fatal(1,"flags %h %b",c,rd);
        if(valid[i]!=0) begin
            ones=$countones(c);
            if(decoded!==symbols[i] || dr!==((ones==5)?(rd^de):(ones==6))) $fatal(1,"decode %h",c);
        end
    end
    if(n!=536 || unique_codes!=464) $fatal(1,"count %d %d",n,unique_codes);
    $display("PASS codec 1024 enc / 2048 dec, 536 legal RD pairs, 464 distinct codes");
`ifdef PARRETTO
    $display("PASS Parretto encoder output + decoder function, all 536 legal pairs");
`endif
end
endmodule
