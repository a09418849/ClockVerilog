`timescale 1ns/1ps
module tb;
reg HCLK=0,HRESETn=0,cmd_valid=0;
always #5 HCLK=~HCLK;
wire HSEL=1,cfg_hmastlock=0,cmd_write=0;
reg [2:0] cfg_hburst=0;
wire [2:0] cmd_size=3;
wire [3:0] cmd_prot=3;
reg [63:0] cmd_addr=0;
wire [63:0] cmd_wdata=0;
wire rsp_ready=1;
wire HREADY,HREADYOUT,HRESP,HWRITE,HMASTLOCK,cmd_ready,rsp_valid,rsp_error;
wire [1:0] HTRANS;
wire [2:0] HBURST,HSIZE;
wire [3:0] HPROT;
wire [63:0] HADDR,HRDATA,HWDATA,rsp_rdata;
assign HREADY=HREADYOUT;
amba_ahb_a64_d64_master dut(.*);
amba_ahb_a64_d64_slave mem(.*);
integer n=0,errors=0;reg first=0;reg [2:0] hb;
always @(posedge HCLK) if(HRESETn) begin
 if(HREADY&&HTRANS[1])begin n=n+1;hb=HBURST;end
 if(first&&{HRESP,HREADY}!==2'b11)$fatal(1,"missing cycle 2");
 if(!first&&{HRESP,HREADY}===2'b11)$fatal(1,"missing cycle 1");
 first=HRESP&&!HREADY;
 if(first)errors=errors+1;
end
task run(input [2:0] code,input bad);
 begin
 n=0;cfg_hburst=code;cmd_addr=bad?0:64'h4000000000000000;
 @(negedge HCLK);cmd_valid=1;@(negedge HCLK);cmd_valid=0;
 while(rsp_valid!==1)@(negedge HCLK);
 if(n!=(code==0?1:0)||rsp_error!==(bad || (code!=0)))$fatal(1,"invalid response");
 $display("cfg=%b HBURST=%b actual beats=%0d error=%b",code,hb,n,bad);
 @(negedge HCLK);
 end
endtask
initial begin repeat(5)@(negedge HCLK);HRESETn=1;
run(0,0);run(1,0);run(2,0);run(3,0);run(4,0);run(5,0);run(6,0);run(7,0);run(0,1);
if(errors!=1)$fatal(1,"error count");$display("PASS two-cycle ERROR");$finish;end
initial #8000 $fatal(1,"timeout");
endmodule
