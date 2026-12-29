`timescale 1ps/1ps
module tb_link;
reg p=0,v=0,l=0,r=0,rst=1,hpd=0,inject=0;
integer skew=0,half=13000,slack=0;
always #10000 p=!p;
always #13468 v=!v;
always #3086 l=!l;
initial begin
    if ($value$plusargs("skew=%d",skew)) #1;
    if ($value$plusargs("half=%d",half)) #1;
    #100; #(skew); forever #(half) r=!r;
end
wire req,wr,tps2,run,failed,reply,cr,eq;
wire [11:0] addr;
wire [7:0] value,rb;
wire [1:0] status;
dp_policy host(p,rst,hpd,reply,status,rb,req,wr,addr,value,tps2,run,failed);
dp_dpcd sink_aux(p,l,rst,req,wr,addr,value,cr,eq,reply,status,rb);

integer sent=0,got=0,frames=0,headers=0,bs=0,bars=0;
integer cycles=0,target=1024,high=0;
reg offer=0,take=0;
wire ready,txerr,locked,fault,overflow,valid,sof,eol,msa;
wire [9:0] lane0,lane1;
wire [23:0] a,b,mvid,nvid;
wire [15:0] width,height;
function [23:0] pixel(input integer num);
    pixel=(num*24'h25a1b3) ^ (num>>1) ^ 24'h879a4b;
endfunction
dp_source tx(p,v,l,rst,run,tps2,offer,pixel(sent*2),pixel(sent*2+1),ready,lane0,lane1,txerr);
dp_sink rx(l,r,rst,inject?10'd0:lane0,lane1,take,valid,a,b,sof,eol,
           mvid,nvid,width,height,msa,cr,eq,locked,fault,overflow);
reg [47:0] expected[0:4095];
reg prev_msa=0;
integer mode=0;
always @(negedge v) begin
    offer = !rst && sent<target && ($urandom%7!=0);
end
always @(posedge v) if(!rst && offer && ready) begin
    expected[sent]={tx.even,tx.odd};
    sent<=sent+1;
end
always @(negedge r) take = !rst && mode!=2 && $urandom%9!=0;
always @(posedge r) if(!rst && valid && !mode) begin
    if(got>=sent || {a,b}!==expected[got] || sof!==(got%32==0) || eol!==(got%8==7))
        $fatal(1,"pair %d sent %d actual %h expected %h sof=%b eol=%b",got,sent,{a,b},expected[got],sof,eol);
    if(sof) frames=frames+1;
    got=got+1;
end
always @(posedge l) if(!rst) begin
    if(failed || (run && txerr) || (!mode && (fault || overflow)))
        $fatal(1,"failure %t sent=%d got=%d policy=%b step=%d cr=%b eq=%b tx=%b rx=%b overflow=%b slot=%d",$time,sent,got,failed,host.step,cr,eq,txerr,fault,overflow,tx.slot);
    if(msa && !prev_msa) begin
        if({mvid,nvid,width,height}!=={24'd15019,24'd32768,16'd16,16'd4}) $fatal(1,"MSA %d/%d %dx%d",mvid,nvid,width,height);
        headers=headers+1;
    end
    prev_msa<=msa;
    if(locked && rx.a==9'h1fb) bs=bs+1;
    if(sent-got>high) high=sent-got;
end
task boot;
    begin
        hpd=0; rst=1; offer=0;
        repeat(18) @(negedge p);
        sent=0;got=0;frames=0;headers=0;bs=0;prev_msa=0;
        rst=0;repeat(5) @(negedge p);hpd=1;
        wait(run===1); if(!cr||!eq) $fatal(1,"link ran before training");
    end
endtask
initial begin
    boot;
    wait(got==target);
    repeat(128) @(negedge l);
    if(sent!=target || frames!=32 || headers!=32 || bs!=128 || got!=sent || !rx.empty || !tx.empty)
        $fatal(1,"totals %d %d %d %d %d",sent,got,frames,headers,bs);
    $display("PASS stream frames=%0d pairs=%0d headers=%0d lines=%0d max outstanding pairs=%0d skew=%0d half=%0d",frames,got,headers,bs,high,skew,half);
    mode=1;
    inject=1;repeat(3) @(negedge l);inject=0;
    if(!fault || locked) $fatal(1,"missed corruption");
    mode=2; boot; wait(overflow===1);
    target=64;boot;mode=0;
    wait(got==target);
    if(frames!=2 || headers!=2 || overflow || fault) $fatal;
    $display("PASS corruption, stopped reader overflow, common reset and re-training");
    $finish;
end
initial begin
    #300000000;
    $fatal(1,"timeout req=%b run=%b sent=%d got=%d phase=%d slot=%d empty=%b",req,run,sent,got,tx.phase,tx.slot,tx.empty);
end
endmodule
