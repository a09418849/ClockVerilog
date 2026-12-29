module tb_policy;
reg p=0,rst=1,hpd=0,reply=0;
reg [1:0] status=0;
reg [7:0] rb=0;
wire req,wr,tps2,run,failed;
wire [11:0] addr;
wire [7:0] value;
dp_policy dut(p,rst,hpd,reply,status,rb,req,wr,addr,value,tps2,run,failed);
always #5 p=!p;
task restart;
    begin
        @(negedge p); hpd=0; reply=0;
        repeat(3) @(negedge p);
        if(run!==0 || failed!==0 || req!==0 || tps2!==0) $fatal;
        hpd=1;
    end
endtask
task answer(input [20:0] cmd,input [1:0] result,input [7:0] data);
    begin
        @(negedge p);while (!req) @(negedge p);
        if ({wr,addr,value}!==cmd) $fatal(1,"command %h got %h",cmd,{wr,addr,value});
        reply=1;status=result;rb=data;
        @(negedge p);reply=0;
    end
endtask
task prefix;
    begin
        answer(21'h00100,0,6);
        answer(21'h110006,0,0);
        answer(21'h110102,0,0);
        answer(21'h110221,0,0);
    end
endtask
initial begin
    repeat(8) @(negedge p); rst=0;repeat(6) @(negedge p);
    restart;answer(21'h00100,1,6); if(failed!==1) $fatal;
    restart;answer(21'h00100,0,5); if(failed!==1) $fatal;
    restart;repeat(5) answer(21'h00100,2,0); if(failed!==1) $fatal;
    restart;repeat(170) @(negedge p); if(failed!==1 || req!==0) $fatal;
    restart;prefix;repeat(5) answer(21'h20200,0,1); if(failed!==1) $fatal;
    restart;prefix;answer(21'h20200,0,8'h11);answer(21'h110222,0,0);
    repeat(5) answer(21'h20200,0,8'h17); if(failed!==1) $fatal;
    restart;answer(21'h00100,2,0);prefix;answer(21'h20200,0,8'h11);
    answer(21'h110222,0,0);answer(21'h20200,0,8'h77);answer(21'h110200,0,0);
    if(!run || failed) $fatal;
    restart;
    $display("PASS AUX NACK, low bandwidth, DEFER, timeout, CR/EQ failures, retry, HPD");
    $finish;
end
initial #10000 $fatal(1,"policy timeout");
endmodule
