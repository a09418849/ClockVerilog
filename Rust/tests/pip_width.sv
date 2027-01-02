module tb;
    reg clk=0, take=0;
    always #5 clk=~clk;
    reg [7:0] a,b;
    reg [8:0] c;
    wire [8:0] ref_sum, wide, wrapped, held;
    pip_width dut(clk,a,b,c,take,ref_sum,wide,wrapped,held);
    integer i, differences=0, stalls=0;
    reg [8:0] prev_full, prev_wrap, expected_hold;
    initial begin
        for(i=0;i<=65536;i=i+1) begin
            {a,b}=i[15:0];
            c=(i*13)&511;
            take=(i%5!=0);
            @(posedge clk); #1;
            if(ref_sum!==({1'b0,a}+{1'b0,b}+c)) $fatal(1,"reference %d",i);
            if(i>0) begin
                if (take) expected_hold=prev_full;
                else stalls=stalls+1;
                if(wide!==prev_full || wrapped!==prev_wrap || held!==expected_hold)
                    $fatal(1,"cut or enable %d",i);
                if(wide!=wrapped) differences=differences+1;
            end
            prev_full=ref_sum;
            prev_wrap=((a+b)&255)+c;
        end
        if(differences!=32640 || stalls!=13107) $fatal(1,"coverage");
        $display("PASS pairs=65536 carry=32640 stalls=13107 errors=0");
        $finish;
    end
    initial #700000 $fatal(1,"timeout");
endmodule
