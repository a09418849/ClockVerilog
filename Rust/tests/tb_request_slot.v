`timescale 1ns/1ps
module tb_request_slot;
    reg clk, rst, link_up, req_valid, req_last, rsp_ready;
    reg [7:0] req_data;
    wire req_ready, rsp_valid;
    wire [8:0] response;
    integer i, accepted, retired;

    request_slot dut(
        .clk(clk), .rst(rst), .link_up(link_up), .req_valid(req_valid),
        .req_data(req_data), .req_last(req_last), .rsp_ready(rsp_ready),
        .req_ready(req_ready), .rsp_valid(rsp_valid), .response(response)
    );

    // Inspect handshake conditions before the edge, then let NBA updates settle.
    task tick;
        begin
            #2;
            if (req_valid && req_ready) accepted = accepted + 1;
            if (rsp_valid && rsp_ready) retired = retired + 1;
            clk = 1; #2; clk = 0; #2;
        end
    endtask
    task check_full;
        begin
            if (rsp_valid !== 1'b1 || req_ready !== 1'b0 || response !== i[8:0])
                $fatal(1, "item %0d: valid=%b ready=%b data=%h", i, rsp_valid, req_ready, response);
        end
    endtask

    initial begin
        clk=0; rst=1; req_valid=0; link_up=0; req_last=0; req_data=0; rsp_ready=0;
        accepted=0; retired=0;
        repeat (6) tick;
        rst=0;
        repeat (4) tick;
        for (i=0; i<512; i=i+1) begin
            {req_last, req_data} = i[8:0];
            req_valid=1; link_up=0; #1;
            if (req_ready !== 0 || rsp_valid !== 0) $fatal(1, "unavailable link");
            tick;
            link_up=1; #1;
            if (req_ready !== 1 || rsp_valid !== 0) $fatal(1, "expected empty slot");
            tick;
            req_valid=0; link_up=0;
            req_last=~i[8]; req_data=(i[7:0] == 8'h4b) ? 8'h27 : ~i[7:0];
            #1; check_full;
            repeat (i % 4) begin
                tick;
                check_full;
            end
            link_up=1; rsp_ready=1; #1;
            check_full;
            tick;
            rsp_ready=0;
            if (rsp_valid !== 0 || req_ready !== 1) $fatal(1, "response did not retire");
        end
        if (accepted != 512 || retired != 512) $fatal(1, "counts %0d/%0d", accepted, retired);
        $display("PASS request_slot accepted=%0d retired=%0d", accepted, retired);
        $finish;
    end
endmodule
