`timescale 1ns/1ps
module tb;
parameter W=8,A=7,B=27;
reg wc=0,rc=0,rst=1,go=0,pop=0;
always #(A*0.5) wc=~wc;
initial begin #0.25; forever #(B*0.5) rc=~rc;end
integer sent=0,got=0,capacity=0,stalls=0;
reg [15:0] lfsr=16'h3235;
reg [W-1:0] last;
reg stalled=0;
wire ready,valid;
wire [W-1:0] out;
function automatic [W-1:0] pat(input integer n);
pat=(n*32'h187f245d)^32'h226819d3^(n>>4);
endfunction
wire [W-1:0] data=pat(sent);
wire push=go && sent<512;
prefetch_fifo dut(wc,rc,rst,data,push,ready,out,valid,pop);
always @(posedge wc) if(go)begin
 if(ready!==0 && ready!==1)$fatal(1,"ready X");
 if(push && ready)sent<=sent+1;
end
always @(negedge rc) if(go && capacity)begin
 lfsr<={lfsr[14:0],lfsr[15]^lfsr[13]^lfsr[12]^lfsr[10]};
 pop<=lfsr[1]||lfsr[3];
end
always @(posedge rc) if(go)begin
 if(valid!==0 && valid!==1)$fatal(1,"valid X");
 if(stalled && (valid!==1 || out!==last))$fatal(1,"unstable under stall");
 if(valid && !pop)stalls<=stalls+1;
 stalled<=valid && !pop;last<=out;
 if(valid && pop)begin
  if(got>=sent || out!==pat(got))$fatal(1,"bad data %d",got);
  got<=got+1;
 end
end
initial begin
 #500.125 rst=0; #500 go=1;
 #2000 capacity=sent;
 if(capacity!=17||got!=0||ready!==0)$fatal(1,"capacity %d",capacity);
 wait(got==512); repeat(20)@(negedge rc);
 if(sent!=512 || got!=512 || valid!==0 || stalls<1)$fatal(1,"end");
 $display("PASS width=%0d W/R=%0d/%0d capacity=%0d tx=%0d rx=%0d stalls=%0d",W,A,B,capacity,sent,got,stalls);
 $finish;
end
initial #100000 $fatal(1,"timeout");
endmodule
