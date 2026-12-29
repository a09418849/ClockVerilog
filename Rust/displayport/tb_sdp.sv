module tb_sdp;
reg clk=0,h;
reg [31:0] data,received;
wire [31:0] parity;
wire mismatch;
dp_sdp_parity dut(clk,data,h,received,parity,mismatch);
integer i,j;
reg [7:0] acc;
reg [31:0] expected;
reg [3:0] x,z;
`ifdef PARRETTO
`include "ref_sdp.vh"
`endif
initial begin
    for(i=0;i<8192;i=i+1) begin
        data=$urandom;h=i%2;
        acc=0;expected=0;
        for(j=0;j<8;j=j+1) begin
`ifdef PARRETTO
            acc=rs_step(acc,data[j*4+:4]);
`else
            x=acc[7:4]^data[j*4+:4];
            z=(x<<1)^(x[3]?4'd3:4'd0);
            acc={acc[3:0]^x^z,z};
`endif
            if(h && j%2) begin
                expected[(j/2)*8+:8]={acc[3:0],acc[7:4]};
                acc=0;
            end
        end
        if(!h) expected[7:0]={acc[3:0],acc[7:4]};
        received=expected;#1;
        if(parity!==expected || mismatch!==0) $fatal(1,"parity word %x",data);
        received=expected^(1<<(i%(h?32:8)));#1;
        if(mismatch!==1) $fatal;
    end
    $display("PASS SDP parity and bit errors on 8192 header/data words");
end
endmodule
