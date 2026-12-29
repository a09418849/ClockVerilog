module tb_whiten;
reg clk=0,rst=1,en=0;
reg [8:0] din=0;
wire [8:0] dout;
dp_whiten dut(clk,rst,en,din,dout);
reg [15:0] seq16=16'hffff;
reg [8:0] expected;
integer i,j;
`ifdef PARRETTO
`include "ref_whiten.vh"
reg [15:0] upstream;
`endif
task tick;
    begin #1 clk=1; #1 clk=0; end
endtask
initial begin
    repeat(8) tick;
    rst=0;repeat(6) tick;
    for(i=0;i<32768;i=i+1) begin
        en=i%13!=2;
        din=$urandom;
        if (i%277==0) din=9'h11c;
        if (i%277==1) din=9'h000;
        expected=din;
`ifdef PARRETTO
        upstream=(din==9'h11c)?16'hffff:(en?calc_lfsr(seq16):seq16);
`endif
        if(din==9'h11c) seq16=16'hffff;
        else if(en) begin
            for(j=0;j<8;j=j+1) begin
                if (!din[8]) expected[j]=din[j]^seq16[15];
                seq16=(seq16<<1)^(seq16[15]?16'h0039:16'd0);
            end
        end
        #1;
        if(dout!==expected) $fatal(1,"whitening i=%d got=%x expected=%x",i,dout,expected);
        tick;
`ifdef PARRETTO
        if(dut.lfsr!==upstream) $fatal(1,"Parretto LFSR %d",i);
`endif
        if(dut.lfsr!==seq16) $fatal(1,"LFSR state %d",i);
    end
    $display("PASS 32768 serial LFSR steps of eight bits, K bypass, gaps, SR");
end
endmodule
