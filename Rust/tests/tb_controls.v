module tb_controls;
    reg clk, rst_n, we;
    reg [1:0] addr;
    reg [7:0] data;
    wire [7:0] value;
    wire [15:0] extended;
    wire [5:0] flags;
    wire active, sampled;
    integer i;
    controls dut(clk, rst_n, we, addr, data, value, flags, extended, active, sampled);
    task tick;
        begin #2; clk=1; #2; clk=0; #2; end
    endtask
    initial begin
        clk=0; we=0; addr=0; data=0; rst_n=1; #2; rst_n=0;
        tick;
        if (sampled !== 0 || active !== 0) $finish;
        rst_n=1; we=1;
        for (i=0;i<256;i=i+1) begin
            data=i; addr=i; tick;
            if (value !== data || sampled !== 1 || active !== 1) $finish;
            if (extended !== (i < 128 ? i : i+65280)) $finish;
            if (flags !== {i!=0, i==255, ^data, i==0, i!=255, ~^data}) $finish;
        end
        we=0;
        for (i=0;i<4;i=i+1) begin
            addr=i; #2;
            if (value !== 252+i) $finish;
        end
        rst_n=0; #2;
        if (active !== 0 || sampled !== 1 || value !== 255) $finish;
        tick;
        if (sampled !== 0) $finish;
        for (i=0;i<4;i=i+1) begin
            addr=i; #2;
            if (value !== 0) $finish;
        end
        $display("PASS controls 256 values, 4 words, stopped clock and reset");
        $finish;
    end
endmodule
