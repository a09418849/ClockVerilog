`timescale 1ns/1ps
module tb_pipeline;
    reg clk=0;
    always #5 clk=~clk;
    reg [31:0] a=0,c=0,d=0,offset=0;
    wire [31:0] y1,y2;
    pipeline dut(.clk(clk),.a(a),.c(c),.d(d),.offset(offset),.y1(y1),.y2(y2));
    reg [31:0] prev1,prev2,now;
    integer i, failures=0;
    initial begin
        for(i=0;i<100;i=i+1) begin
            @(negedge clk);
            a=17*i+3; c=31*i+11; d=7*i+1; offset=3*i+9;
            now=(a*d)+(c*d)+offset;
            @(posedge clk); #1;
            $display("PIPE %0d %h %h %h %h %h %h",i,a,c,d,offset,y1,y2);
            if(i>=1 && y1!==prev1) begin $display("FAIL y1 %0d",i); failures=failures+1; end
            if(i>=2 && y2!==prev2) begin $display("FAIL y2 %0d",i); failures=failures+1; end
            prev2=prev1; prev1=now;
        end
        if(failures==0) $display("PASS pipeline latency and operand alignment");
        $finish;
    end
endmodule
