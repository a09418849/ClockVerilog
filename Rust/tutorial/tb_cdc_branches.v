`timescale 1ns/1ps
// Exercise priority and hold behavior with stable source data at each capture.
module tb_cdc_branches;
    reg src = 0, dst = 0, take, clear;
    reg [7:0] payload, fallback, local_data, expected_a, expected_b;
    wire [7:0] a, b;
    integer i;
    cdc_branches dut(src, dst, payload, fallback, take, clear, local_data, a, b);
    always #3 src = ~src;
    always #5 dst = ~dst;
    initial begin
        for (i=0; i<1024; i=i+1) begin
            @(negedge dst);
            take = 0;
            clear = 1;
            payload = i/4;
            fallback = ~payload;
            local_data = i*71;
            @(negedge dst);
            take = (i%4 < 2);
            clear = (i%2 == 0);
            @(posedge dst);
            if (take) begin
                expected_a = payload + 1;
                expected_b = clear ? 0 : local_data;
            end else begin
                expected_a = clear ? 0 : fallback;
            end
            #1;
            if (a !== expected_a || b !== expected_b)
                $fatal(1, "CDC branch mismatch at vector %0d", i);
        end
        $display("PASS 1024 CDC branch vectors");
        $finish;
    end
endmodule
