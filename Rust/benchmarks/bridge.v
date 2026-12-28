`timescale 1ns/1ps
module tb;
reg HCLK=0,HRESETn=0,HSEL=1,HWRITE=0,HMASTLOCK=0,APB_NONSECURE=1;
always #5 HCLK=~HCLK;
reg [1:0] HTRANS=0;
reg [2:0] HSIZE=2,HBURST=0;
reg [3:0] HPROT=2;
reg [31:0] HADDR=0,HWDATA=0;
wire PCLK,PRESETn,PSEL,PENABLE,PREADY,PSLVERR,PWRITE,HRESP,HREADYOUT,HREADY;assign HREADY=HREADYOUT;
wire [31:0] PADDR,PWDATA,PRDATA,HRDATA;
wire [3:0] PSTRB;
wire [2:0] PPROT;
amba_ahb_to_apb_a32_d32_converter bridge(.*);
amba_ahb_to_apb_a32_d32_slave #(.WAIT_CYCLES(5)) slave(.*);
integer cnt=0,errs=0,waits=0;
reg first=0;
always @(posedge HCLK) if(HRESETn) begin
 if(PSEL)begin
  if(PPROT!==3'b111||PSTRB!==(PWRITE?15:0))$fatal(1,"prot/strb");
  if(PENABLE&&PREADY)cnt=cnt+1;
  if(PENABLE&&!PREADY)waits=waits+1;
 end
 if(first && {HRESP,HREADY}!==2'b11) $fatal(1,"second cycle");
 if(!first && {HRESP,HREADY}===2'b11) $fatal(1,"missing first");
 first=HRESP&&!HREADY;
 if(first) errs=errs+1;
end
task tx(input w,input [31:0] a,input [2:0] size,input [2:0] burst,input [31:0] data,input bad,input mapped);
 integer before_cnt;
 begin
 before_cnt=cnt;HADDR=a;HTRANS=2;HSIZE=size;HBURST=burst;HWRITE=w;
 @(negedge HCLK);HTRANS=0; HWDATA=data;
 while(HREADY!==1) @(negedge HCLK);
 if(HRESP!==bad || (!bad&&!w&&HRDATA!==data)||cnt!==before_cnt+mapped) $fatal(1,"bad tx %h data=%h resp=%d count=%d",a,HRDATA,HRESP,cnt);
 end
endtask
initial begin
 repeat(4) @(negedge HCLK);HRESETn=1;
 tx(1,4,2,0,'h12345678,0,1);
 tx(0,4,2,1,'h12345678,0,1);
 tx(0,4,0,0,0,1,0);
 tx(0,4,1,0,0,1,0);
 tx(0,6,2,0,0,1,0);
 tx(0,4,2,3,0,1,0);
 tx(0,128,2,0,0,1,1);
 tx(1,8,2,0,'hfacefeed,0,1);
 tx(0,8,2,0,'hfacefeed,0,1);
 @(negedge HCLK);
 if(errs!=5||cnt!=5||waits!=25) $fatal(1,"counts %d %d %d",errs,cnt,waits);
 $display("PASS bridge 9 back-to-back requests, 5 two-cycle errors, 5 APB transfers, 25 wait cycles");$finish;
end
initial #8000 $fatal(1,"timeout");
endmodule
