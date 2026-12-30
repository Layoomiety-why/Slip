// All examples are fictional. Rebuild relative dates only on the first visit.
function demoData(){
  const samples={
    'ego/ahamoments':[
      '今天把书桌移到了窗边。以前总以为自己需要更大的桌子，其实只是想在抬头的时候看见树。\n\n有些需求，要换个位置才看得清。',
      '散步的时候突然想通了昨天卡住的问题。\n\n下次遇到这种情况，先把问题写成一句话，然后出去走十分钟。',
      '一本书读完以后，我想留下什么？\n\n一个好问题\n\n一个能解释生活的例子\n\n一个马上能试的小改变\n\n一段想再读一次的话',
      '把今天最想完成的事写在纸上。\n\n只写一件，其他的留在背面。'],
    'ego/mistake':['开会前忘了留十分钟检查投影。下次把准备时间也写进日历。','读完就划线，隔天却说不出为什么。试着添一句自己的解释。'],
    'ego/pleasure':['傍晚的风从河面吹过来，整条路都是桂花香。','清早买到了刚出炉的面包。','今天在街角发现了一家只卖旧书的小店。'],
    'ego/question':['如果只保留三个常用工具，会选哪三个？','为什么在陌生的城市更容易注意到路边的小事？','怎样判断自己是真的理解了一个概念？ #knowledge/学习','一个好标题要回答什么问题？'],
    'ego/thought':['**写作练习**\n\n每天记录一个具体的场景，少用形容词。','周末想做一份自己的城市散步地图。','试试把会议记录写成「决定、理由、下一步」。'],
    'ego/to-do':['周末清单\n\n- 整理相册\n- 换一条自行车内胎\n- 还书','给绿萝换盆。'],
    'collection':['## 山的颜色\n\n记住这组不同距离的青绿色。\n\n![山景](slip:demo)','书店的木章、小票和车票可以做成一页旅行手账。'],
    'input':['看完展览，记住了入口处的一张手绘平面图。','听了一期关于城市声音的节目。'],
    'knowledge/学习':['一个练习方法\n\n1. 合上书\n2. 用自己的话解释\n3. 对照原文补上遗漏','Markdown 里，`# 标题` 和 `#标签` 用空格区分。'],
    'knowledge/跑步':['清晨沿着河堤跑了五公里，最后一段路很安静。','周日路线：公园南门 → 河堤 → 旧桥 → 咖啡店。'],
    'knowledge/摄影':['阴天适合观察建筑的线条，光影对比更柔和。','日落之后再等一会儿，天空会变成蓝紫色。'],
    'reading':['读书会讨论题：故事里最值得保留的细节是什么？','> 书页之间，夹着一张去年的车票。\n\n可以拿来当短篇的开头。'],
    'sentence':['雨停了，屋檐还在慢慢地数着时间。','拐进巷子以后，城市忽然安静下来。','阳光越过书架，在地上铺了一条窄窄的路。'],
    'tempbox':['下次试试把晚饭后的半小时留给画画。']
  };
  const notes=[];
  const days=[1,1,1,1,4,8,13,16,18,18,23,29,34,41,42,52,63,69,75,81];
  for(const [tag,lines] of Object.entries(samples)) for(const line of lines){
    const i=notes.length, d=new Date();
    d.setDate(d.getDate()-(days[i]??(96+(i-20)*14)));
    d.setHours(i<4?[15,15,13,13][i]:8+i%12,i<4?[30,13,57,42][i]:i*13%60,0,0);
    notes.push({id:i+1,time:+d,text:'#'+tag+'\n\n'+line});
  }
  const art='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 780 330" width="780" height="330"><rect width="780" height="330" fill="#e4ece7"/><circle fill="#f8b887" cx="530" cy="103" r="49"/><path fill="#b2c8c3" d="M0 135L150 60 380 195 640 98 780 145V330H0"/><path fill="#75a49c" d="M0 270L330 115 530 211 780 140V330H0"/><path fill="#396962" d="M0 183L300 270 540 185 780 268V330H0"/></svg>';
  return {notes,images:{demo:'data:image/svg+xml;charset=utf-8,'+encodeURIComponent(art)},pins:[],drafts:{}};
}
