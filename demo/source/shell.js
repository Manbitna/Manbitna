(() => {
  const paths={
    home:'<path d="m3 10 9-7 9 7v10H3z"/><path d="M9 20v-7h6v7"/>',
    today:'<rect x="3" y="3" width="7" height="8" rx="2"/><rect x="14" y="3" width="7" height="5" rx="1.5"/><rect x="3" y="15" width="7" height="6" rx="2"/><rect x="14" y="12" width="7" height="9" rx="2"/>',
    calendar:'<rect x="3" y="5" width="18" height="16" rx="3"/><path d="M7 3v5m10-5v5M3 11h18m-14 4h3m4 0h3"/>',
    attendance:'<rect x="4" y="5" width="16" height="16" rx="2"/><rect x="9" y="3" width="6" height="4" rx="1"/><path d="m8 14 3 3 5-6"/>',
    users:'<circle cx="9" cy="8" r="3"/><path d="M2 20v-2a7 7 0 0 1 14 0v2M16 5a3.5 3.5 0 0 1 0 7m2 2q4 1 4 6"/>',
    mail:'<rect x="2.5" y="5" width="19" height="14" rx="2.5"/><path d="m3 6 9 7 9-7"/>',
    wallet:'<path d="M20 8H4V6l13-3v4M4 8v12h17V8z"/><path d="M21 12h-6v4h6"/>',
    phone:'<rect x="6" y="2" width="12" height="20" rx="3"/><path d="M10 5h4m-3 14h2"/>',
    book:'<path d="M12 6q-5-4-10-2v14q5-2 10 2 5-4 10-2V4q-5-2-10 2v14"/>',
    leaf:'<path d="M4 18C3 7 10 3 21 3c-1 11-5 17-15 16M3 22 16 9m-8 8v-5"/>',
    palette:'<path d="M12 3a9 9 0 1 0 1 18c2-.5 2-2 1-3s-1-3 1-3h3c5 0 3-10-3-12z"/><circle cx="7" cy="10" r="1"/><circle cx="11" cy="7" r="1"/><circle cx="16" cy="8" r="1"/>',
    roles:'<circle cx="12" cy="8" r="3.5"/><path d="M4 20a8 8 0 0 1 16 0"/>',
    play:'<path d="m8 4 12 8-12 8z"/>',menu:'<path d="M3 6h18M3 12h18M3 18h18"/>',
    reset:'<path d="M4 8a8 8 0 1 1 0 8M4 3v5h5"/>',close:'<path d="m6 6 12 12M6 18 18 6"/>',
    check:'<path d="m4 12 5 5 11-11"/>', search:'<circle cx="10" cy="10" r="6"/><path d="m15 15 6 6"/>',
    bell:'<path d="M5 17h14l-2-3V9a5 5 0 0 0-10 0v5zM10 20h4"/>',
    school:'<path d="m2 10 10-7 10 7M4 9v12h16V9M9 21v-6h6v6"/>',
    'message-circle':'<path d="M21 11a9 9 0 0 1-13 8l-5 2 1-5A9 9 0 1 1 21 11z"/>',
    send:'<path d="m3 11 18-8-6 18-3-8zM12 13l9-10"/>',clock:'<circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/>'
  };
  const pages={today:['اليوم الدراسي','today'],schedule:['الجدول والاستخلاف','calendar'],attendance:['سجل الحضور','attendance'],people:['دليل المدرسة','users'],inbox:['صندوق المراسلات','mail'],finance:['الرسوم والأجور','wallet'],parent:['تطبيق وليّ الأمر','phone'],student:['فضاء الطالب','book']};
  const roles={director:['مدير المدرسة',['today','schedule','attendance','people','inbox','finance']],teacher:['المعلّمة',['attendance','inbox']],parent:['وليّة الأمر',['parent']],student:['الطالبة',['student']],finance:['مسؤول المالية',['finance']]};
  const themes={pine:['الصنوبر والنحاس','#123F3A','#AC552F','#F8F7F3'],cobalt:['الكوبالت والمشمشي','#28469A','#EC956C','#F8F4EA'],olive:['الزيتوني والزعفراني','#505D2C','#E4AA3B','#F8F4E5'],berry:['الرّماني والذهبي','#792D49','#BE994F','#FBF3EC'],clay:['الطيني والفستقي','#984932','#B8C68A','#FCF3E8']};
  const steps=[['director','today','ابدأ من الحصة التي تحتاج إلى معلّمة بديلة.'],['director','schedule','اختر المعلّمة البديلة للحصة ثم اعتمد التكليف.'],['teacher','attendance','سجّل حضور تلاميذ الشعبة واحفظ السجل.'],['teacher','inbox','أرسل إشعار تغيير القاعة إلى أولياء الأمور.'],['parent','parent','افتح الإشعار ثم أكّد الاطّلاع أو أرسل ردًا خاصًا.'],['student','student','طالع جدول ليلى وسجلّ حضورها.'],['finance','finance','سجّل دفعة للعائلة وافتح الوصل ثم راجع أجور المعلّمين.'],['director','people','افتح ملف تلميذ للاطّلاع على جهة الاتصال المسجّلة.']];
  const fresh=()=>({role:'director',page:'today',theme:'pine',cover:'',attendance:null,notice:null,ack:false,reply:'',payment:0,tour:-1});
  const key='manbitna-showcase-v1';
  let initial={}; try{initial=JSON.parse(localStorage.getItem(key))||{}}catch{}
  const state=Object.assign(fresh(),initial);let menu=false,timer;
  const icon=(k,n=20)=>'<svg class="ico" width="'+n+'" height="'+n+'" viewBox="0 0 24 24" aria-hidden="true">'+(paths[k]||paths.book)+'</svg>';
  const escape=s=>String(s??'').replace(/[&<>"']/g,ch=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[ch]));
  function save(){try{localStorage.setItem(key,JSON.stringify(state))}catch{}}
  function applyTheme(){const [,primary,accent,paper]=themes[state.theme]||themes.pine;const style=document.documentElement.style;style.setProperty('--primary',primary);style.setProperty('--accent',accent);style.setProperty('--paper',paper);style.setProperty('--soft','color-mix(in srgb,'+primary+' 7%, white)');document.querySelector('meta[name="theme-color"]').content=primary;}
  function go(p){if(!roles[state.role][1].includes(p))return;state.page=p;menu=false;save();render();window.scrollTo(0,0);}
  function toast(s){let f=document.getElementById('feedback');f.textContent=s;f.classList.add('on');clearTimeout(timer);timer=setTimeout(()=>f.classList.remove('on'),2600);}
  const btn=(attr,label,ic,cls='')=>'<button type="button" '+attr+' class="topbtn '+cls+'" title="'+label+'" aria-label="'+label+'">'+icon(ic,17)+'<span class="'+(ic==='palette'?'colabel':ic==='play'?'tourlabel':'')+'">'+label+'</span></button>';
  function activeScreen(){if(['today','schedule','people','attendance'].includes(state.page))return window.opsScreen(state.page);if(state.page==='finance')return window.financeScreen(state.page);return window.familyScreen(state.page);}
  function render(){
    if(!roles[state.role])state.role='director';if(!roles[state.role][1].includes(state.page))state.page=roles[state.role][1][0];
    applyTheme();const role=roles[state.role],cur=pages[state.page],t=Number(state.tour),show=Number.isInteger(t)&&t>=0&&t<steps.length;
    const rail=role[1].map(k=>'<button data-page="'+k+'" '+(k===state.page?'aria-current="page"':'')+'>'+icon(pages[k][1])+'<span>'+pages[k][0]+'</span></button>').join('');
    document.getElementById('root').innerHTML='<div class="shell '+(menu?'menu-open':'')+'"><button class="rail-backdrop" data-shell="menu" aria-label="إغلاق القائمة"></button><aside class="rail"><div class="school-id"><span class="crest">'+icon('leaf',32)+'</span><div><strong>مدرسة السدر</strong><small>الجزائر · إدارة المدرسة</small></div></div><nav class="railnav" aria-label="التنقل الرئيسي">'+rail+'</nav><div class="shell-foot"><button data-shell="reset">'+icon('reset',17)+'إعادة ضبط العرض</button><div class="provider"><img src="assets/manbitna.svg" alt="منبتنا"><bdi>manbitna.com</bdi></div></div></aside><div class="stage"><header class="topbar"><div class="crumb">'+btn('data-shell="menu"','القائمة','menu','mobile-menu')+'<span>مدرسة السدر</span><i> / </i><b>'+cur[0]+'</b></div><div class="top-controls">'+btn('data-shell="tour"','جولة العرض','play')+btn('data-shell="palette"','الألوان','palette')+btn('data-shell="roles"',role[0],'roles')+'</div></header>'+(show?'<div class="tour-strip"><div><small>جولة العرض · '+(t+1)+' / '+steps.length+'</small> '+steps[t][2]+'</div><div class="tour-actions"><button data-shell="tour-next">'+(t===steps.length-1?'إنهاء الجولة':'الخطوة التالية')+'</button><button class="quiet" data-shell="tour-exit">إغلاق</button></div></div>':'')+'<main id="view" tabindex="-1" class="shell-main">'+activeScreen()+'</main><footer class="view-footer"><span>عرض توضيحي ببيانات افتراضية</span><span>منبتنا · مدرسة السدر</span></footer></div></div>';
  }
  function modal(title,body){const d=document.getElementById('control-dialog');d.innerHTML='<div class="dlgbody"><div class="dlghead"><h2 id="dialog-title">'+title+'</h2><button class="dialog-close" data-shell="close" aria-label="إغلاق">'+icon('close',18)+'</button></div>'+body+'</div>';if(!d.open)d.showModal();}
  function close(){const d=document.getElementById('control-dialog');if(d.open)d.close();}
  function step(i){close(); if(i>=steps.length){state.tour=-1;state.role='director';go('today');toast('اكتملت الجولة');return} state.tour=i;state.role=steps[i][0];go(steps[i][1]);}
  document.addEventListener('click',e=>{const b=e.target.closest('[data-shell],[data-page],[data-role-choice],[data-theme-choice]');if(!b)return;
    if(b.dataset.page){go(b.dataset.page);return}
    if(b.dataset.roleChoice){close();state.role=b.dataset.roleChoice;state.tour=-1;go(roles[state.role][1][0]);return}
    if(b.dataset.themeChoice){close();state.theme=b.dataset.themeChoice;save();render();return}
    switch(b.dataset.shell){
      case 'menu':menu=!menu;render();break;
      case 'close':close();break;
      case 'palette':modal('ألوان العرض',Object.entries(themes).map(([k,v])=>'<button class="choice" data-theme-choice="'+k+'" aria-pressed="'+(state.theme===k)+'"><span class="dot" style="background:'+v[1]+'"></span><span class="dot" style="background:'+v[2]+'"></span>'+v[0]+'</button>').join(''));break;
      case 'roles':modal('عرض الواجهة بصفة',Object.entries(roles).map(([k,v])=>'<button class="choice" data-role-choice="'+k+'" aria-pressed="'+(state.role===k)+'">'+icon(pages[v[1][0]][1])+' '+v[0]+'</button>').join(''));break;
      case 'tour':modal('يوم في مدرسة السدر','<p>تابع حصة تحتاج إلى استخلاف، ثم جرّب الحضور والمراسلات من حساب المعلّمة ووليّة الأمر.</p><button class="choice" data-shell="tour-begin">'+icon('play')+'بدء الجولة</button>');break;
      case 'tour-begin':step(0);break;
      case 'tour-next':step(state.tour+1);break;
      case 'tour-exit':state.tour=-1;save();render();break;
      case 'reset':modal('بدء عرض جديد','<p>تُمسح تغييرات هذه التجربة على هذا الجهاز، بما فيها الحضور والرسائل والدفعات التجريبية.</p><button class="choice" data-shell="reset-confirm">إعادة ضبط العرض</button>');break;
      case 'reset-confirm':{let theme=state.theme;for(const k of Object.keys(state))delete state[k];Object.assign(state,fresh(),{theme});save();location.reload();break}
    }});
  window.demo={state,save,render,go,toast,icon,escape};
  document.addEventListener('DOMContentLoaded',render);
})();
