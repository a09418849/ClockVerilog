`timescale 1ns/1ps
module tb_pairs;
    reg clk, clear, start;
    reg [15:0] faults;
    reg [1:0] addr;
    reg [7:0] delta;
    wire a0, a1, b0, b1;
    wire [7:0] v0, v1;
    alarm_before a(.clk(clk), .clear(clear), .faults(faults), .alarm(a0));
    alarm_after  b(.clk(clk), .clear(clear), .faults(faults), .alarm(a1));
    pulse_before c(.clk(clk), .clear(clear), .start(start), .busy(b0));
    pulse_after  d(.clk(clk), .clear(clear), .start(start), .busy(b1));
    lanes_before e(.clk(clk), .clear(clear), .addr(addr), .delta(delta), .value(v0));
    lanes_after  f(.clk(clk), .clear(clear), .addr(addr), .delta(delta), .value(v1));
    wire [7:0] data0, data1;
    wire [23:0] w0, w1;
    bank_before g(clk, clear, addr, start, delta, data0);
    bank_after  h(clk, clear, addr, start, delta, data1);
    ring_before j(clk, clear, addr, delta, w0);
    ring_after  l(clk, clear, addr, delta, w1);
    reg [7:0] bank [0:3];
    reg [7:0] ring [0:3];
    reg [23:0] window;
    integer i, k, seed, until_cycle;
    reg sticky;
    reg [7:0] ref_lane [0:3];
    initial begin
        seed = 947;
        clk = 0;
        for (i = 0; i < 4096; i = i+1) begin
            clear = i % 127 == 0;
            start = (i % 53 == 1) || (i % 53 == 4) || (i % 103 == 0);
            faults = (i % 17 == 0) ? $random(seed) : 0;
            addr = $random(seed);
            delta = $random(seed);
            #5 clk = 1;
            if (clear) begin
                sticky = 0;
                until_cycle = i;
                for (k=0; k<4; k=k+1) begin
                    ref_lane[k] = 0;
                    bank[k] = 0;
                    ring[k] = 0;
                end
            end else begin
                if (start) bank[addr] = delta;
                ring[addr] = delta;
                if (faults != 0) sticky = 1;
                if (start) until_cycle = i + 16;
                ref_lane[addr] = ref_lane[addr] + delta;
            end
            window = {ring[(addr+2)%4],ring[(addr+1)%4],ring[addr]};
            #3;
            if (w0 !== window || w1 !== window ||
                data0 !== bank[addr] || data1 !== bank[addr])
                $fatal(1, "storage mismatch cycle %d", i);
            if (a0 !== sticky || a1 !== sticky ||
                b0 !== (i < until_cycle) || b1 !== (i < until_cycle) ||
                v0 !== ref_lane[addr] || v1 !== ref_lane[addr])
                $fatal(1, "pair mismatch cycle %d", i);
            #2 clk = 0;
        end
        $display("PASS 4096 cycles per pair");
    end
endmodule
