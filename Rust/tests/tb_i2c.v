`timescale 1ns/1ps
module tb_i2c;
    reg clk = 0, rst = 1;
    always #5 clk = ~clk;
    reg req_valid = 0, req_read = 0;
    reg [6:0] req_addr = 7'h52;
    reg [7:0] req_wdata = 8'ha6;
    wire req_ready, busy, error, done;
    wire [7:0] rx;
    wire scl, sda;
    pullup (scl);
    pullup (sda);
    reg slave_scl_low = 0, slave_sda_low = 0;
    assign scl = slave_scl_low ? 1'b0 : 1'bz;
    assign sda = slave_sda_low ? 1'b0 : 1'bz;
    i2c_master dut(.clk(clk),.rst(rst),.scl(scl),.sda(sda),
       .req_valid(req_valid),.req_addr(req_addr),.req_read(req_read),
       .req_wdata(req_wdata),.req_ready(req_ready),.busy(busy),
       .rx(rx),.error(error),.done(done));
    integer failures = 0;
    task check;
        input condition;
        input [8*100-1:0] label;
        begin
            if (condition !== 1'b1) begin
                $display("FAIL %0s", label);
                failures = failures + 1;
            end
        end
    endtask
    task read_byte;
        output [7:0] byte_read;
        integer i;
        begin
            for (i = 7; i >= 0; i = i-1) begin
                @(posedge scl); #1;
                byte_read[i] = sda;
            end
        end
    endtask
    task ack;
        input is_nack;
        input stretch;
        begin
            @(negedge scl); #1; slave_sda_low = !is_nack;
            if (stretch) begin
                slave_scl_low = 1;
                #18000; slave_scl_low = 0;
            end
            @(posedge scl); #1;
            $display("I2C_ACK %b", sda);
            check(sda === is_nack, "slave ACK level");
            @(negedge scl); #1; slave_sda_low = 0;
        end
    endtask
    task send_byte;
        input [7:0] value;
        integer i;
        begin
            // Called in low phase directly following address ACK.
            for(i=7;i>=0;i=i-1) begin
                slave_sda_low = !value[i];
                @(posedge scl); #1;
                check(sda === value[i], "slave read data bit");
                @(negedge scl); #1;
            end
            slave_sda_low = 0;
            @(posedge scl); #1;
            $display("I2C_READ_END %b", sda);
            check(sda === 1'b1, "master NACK after final byte");
            @(negedge scl); #1;
        end
    endtask
    task slave_transaction;
        input reading;
        input address_nack;
        input data_nack;
        input stretch;
        reg [7:0] got;
        begin
            // START: SDA goes low while SCL remains high.
            @(negedge sda); #1; check(scl === 1'b1, "START");
            read_byte(got);
            $display("I2C_ADDR %02h", got);
            check(got === {7'h52,reading}, "address and direction");
            ack(address_nack,stretch);
            if (!address_nack) begin
                if (reading) send_byte(8'h5b);
                else begin
                    read_byte(got);
                    $display("I2C_WRITE %02h", got);
                    check(got === 8'ha6,"written byte");
                    ack(data_nack,0);
                end
            end
            // No other rising SDA during SCL high is legal before STOP.
            @(posedge sda); #1;
            while (scl !== 1'b1) begin
                @(posedge sda); #1;
            end
            $display("I2C_STOP");
        end
    endtask
    task run_transaction;
        input reading;
        input address_nack;
        input data_nack;
        input stretch;
        begin
            wait (req_ready === 1'b1);
            @(negedge clk); req_read = reading; req_valid = 1;
            @(negedge clk); req_valid = 0;
            wait (done === 1'b1); #1;
            $display("I2C_DONE %b %b %b %02h", reading, error, busy, rx);
            check(error === (address_nack || data_nack), "request error status");
            if (reading && !address_nack) check(rx === 8'h5b, "read result");
            check(busy === 1'b0, "returns idle");
        end
    endtask
    initial begin
        wait (req_ready === 1'b1);
        slave_transaction(0,0,0,0);
        slave_transaction(1,0,0,1);
        slave_transaction(0,1,0,0);
        slave_transaction(0,0,1,0);
    end
    initial begin
        repeat (12) @(negedge clk);
        rst = 0;
        run_transaction(0,0,0,0);
        run_transaction(1,0,0,1);
        run_transaction(0,1,0,0);
        run_transaction(0,0,1,0);
        if (failures==0) $display("PASS I2C write/read/stretch/address-NACK/data-NACK");
        $finish;
    end
    initial begin
        #5000000; $display("FAIL I2C timeout"); $finish;
    end
endmodule
