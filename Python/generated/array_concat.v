`default_nettype none
module array_concat(
    input wire clk,
    input wire en,
    input wire [1:0] address,
    input wire [7:0] data,
    output reg [15:0] result
);
    reg [15:0] buffer_q_word_0;
    reg [15:0] buffer_q_word_1;
    reg [15:0] buffer_q_word_2;
    reg [15:0] buffer_q_word_3;
    
    
    always @(posedge clk) begin
        if (en) begin
            if (address == 2'd0) buffer_q_word_0[15:0] <= {8'b0, data};
            if (address == 2'd1) buffer_q_word_1[15:0] <= {8'b0, data};
            if (address == 2'd2) buffer_q_word_2[15:0] <= {8'b0, data};
            if (address == 2'd3) buffer_q_word_3[15:0] <= {8'b0, data};
        end
    end
    always @(posedge clk) begin
        result <= ((address == 2'd0) ? buffer_q_word_0[15:0] : ((address == 2'd1) ? buffer_q_word_1[15:0] : ((address == 2'd2) ? buffer_q_word_2[15:0] : ((address == 2'd3) ? buffer_q_word_3[15:0] : 16'd0))));
    end
endmodule
`default_nettype wire
