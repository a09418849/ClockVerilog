`timescale 1ns/1ps
module jpeg_tb;
 reg clk=0,rst=1,start=0,iv=0,last=0;
 reg [7:0] id=0;
 reg [5:0] pop=0;
 wire accept,v;
 wire [31:0] out;
 bit_window dut(clk,rst,start,iv,id,last,pop,accept,v,out);
 reg [71:0] bits=0;
 reg [63:0] seen=0;
 reg [32:0] pops=0;
 integer n=0,off=0,i,j,draining=0,seed=5219,push,pull,checked=0,cycle=0,partial=0;
 always #5 clk=~clk;
 task step;
 begin
  @(posedge clk);
  push=iv && (n<=56);
  pull=(n>=32||(draining&&n>0))?pop:0;
  if(rst||start) begin n=0;draining=0;off=0;bits=0;end
  else begin
   if(push)begin bits[71-n -:8]=id;n=n+8;end
   if(last)draining=1;
   if(pull>n)$fatal;
   bits=bits<<pull;n=n-pull;off=(off+pull)%64;
   pops[pull]=1;
  end
  #1;cycle=cycle+1;
  if(accept!==(n<=56)||v!==((n>=32)||(draining&&n>0)))$fatal(1,"flag at %d",cycle);
  if(v)begin
   for(j=0;j<32&&j<n;j=j+1)if(out[31-j]!==bits[71-j])$fatal(1,"data at %d n=%d j=%d",cycle,n,j);
   checked=checked+1;if(n>=32)seen[off]=1;else partial=partial+1;
  end
 end
 endtask
 initial begin
  repeat(3) step(); rst=0;
  for(i=0;i<20000;i=i+1)begin
   start=(i%300==299);iv=(($random(seed)&7)<7)&&!draining&&!start;id=$random(seed);
   last=(i%300>=270)&&iv&&(n<=56);
   pop=(n>=32)?($unsigned($random(seed))%33):(draining?n:0);
   step();
  end
  if(!(&seen)||!(&pops)||!partial)$fatal;
  $display("PASS cycles=20000 valid=%0d partial=%0d offsets=64 pops=33",checked,partial);
  $finish;
 end
 initial #210000 $fatal(1,"timeout");
endmodule
