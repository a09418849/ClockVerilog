module tb_align;
reg clk=0,rst=1;
reg [9:0] chunk=0,last=0,cur=0;
wire [9:0] word;
wire locked;
wire [3:0] offset;
dp_align dut(clk,rst,chunk,word,locked,offset);
integer i,k;
task tick; begin #1 clk=1;#1 clk=0;end endtask
initial begin
    for(i=0;i<10;i=i+1) begin
        rst=1;chunk=0;last=0;repeat(6) tick;
        rst=0;repeat(5) tick;
        for(k=0;k<32;k=k+1) begin
            cur=k<12 ? ((k%2)?10'h283:10'h17c) : (k*31);
            chunk=({cur,last}>>(10-i));
            #1;
            if(k>=6 && (locked!==1 || offset!==i || word!==last)) $fatal(1,"offset=%d got=%d word=%h want=%h",i,offset,word,last);
            tick;
            last=cur;
        end
    end
    chunk=0;repeat(16386) tick;
    if(locked!==0) $fatal;
    $display("PASS all 10 bit offsets, data recovery, comma timeout");
end
endmodule
