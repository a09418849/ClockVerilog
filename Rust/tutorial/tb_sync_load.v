`timescale 1ns/1ps
module tb_sync_load;
    reg src=0, dst=0, en=0;
    reg [64:0] data, other;
    reg [2:0] history;
    wire [64:0] selected, masked;
    integer i;
    sync_load dut(src, dst, en, data, other, selected, masked);
    always #7 src = !src;
    always #5 dst = !dst;
    always @(posedge dst) history <= {history[1:0], en};
    initial begin
        for (i=0; i<1024; i=i+1) begin
            @(negedge dst);
            en = (i%13 == 0) ? 1'bx : $random;
            data = {$random,$random,$random};
            other = {$random,$random,$random};
            @(posedge dst); #1;
            if (selected !== (history[2] ? data : other)) $fatal(1,"select mismatch at %d",i);
            if (masked !== ({65{history[2]}} & data)) $fatal(1,"mask mismatch at %d",i);
        end
        $display("PASS 1024 synchronized selections and masks");
        $finish;
    end
endmodule
