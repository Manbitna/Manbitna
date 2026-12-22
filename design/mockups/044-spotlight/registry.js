// Fictional grants. D director, T teacher, G guardian, F finance.
const records = [
 // kind, display name, detail, roles, class
 ['student','مَرْيَم بن سالم','الثالثة أ','DTGF','a'],
 ['student','مريم منصوري','الرابعة ب','DTF','b'],
 ['student','أحمد بن علي','الثالثة أ','DTF','a'],
 ['student','يوسف مراد','الخامسة ج','DF','c'],
 ['guardian','سميرة حمودي','وليّة مريم بن سالم','D'],
 ['teacher','يوسف بن يحيى','معلّم القرآن الكريم','D'],
 ['group','الثالثة أ','فوج · ٢٤ تلميذًا','DT','a'],
 ['group','الرابعة ب','فوج · ٢١ تلميذًا','DT','b'],
 ['session','القرآن الكريم','الثالثة أ · ٠٨:٠٠','DT','a'],
 ['session','الرياضيات','الرابعة ب · ٠٩:٠٠','DT','b'],
 ['room','قاعة النور','الطابق الأول','DT'],
 ['payment','وصل ١٢٨','مريم بن سالم','DGF'],
 ['payment','وصل ١٣٠','أحمد بن علي','DF'],
 ['notice','اجتماع الأولياء','إعلان المدرسة','DTGF']
].map(([kind,name,info,roles,group],id)=>({kind,name,info,roles,group,id}))
const kinds={student:'تلميذ',guardian:'وليّ',teacher:'معلّم',group:'فوج',session:'حصة',room:'قاعة',payment:'دفعة',notice:'إعلان'}
const commands=[
 // target, grants, icon, title, synonyms, destination type
 ['student','DT','clipboard-check','تسجيل غياب','غياب غائب غايب تغيب absence','review'],
 ['student','DT','pencil','إضافة ملاحظة','سلوك مدح كتابة اكتب سجل','text'],
 ['student','D','bell','طلب حضور الولي','استدعاء ولي','review'],
 ['student','DF','wallet','تسجيل دفعة','دفع تسديد خلاص paiement','money'],
 ['student','DTG','book-open','عرض تقدّم الحفظ','حفظ قرآن متابعة تقدم','read'],
 ['student','D','phone','الاتصال بالولي','اتصال ولي هاتف','review'],
 ['student','DT','message-circle','مراسلة الولي','رسالة ولي ارسل','text'],
 ['student','G','message-circle','مراسلة الإدارة','رسالة تواصل','text'],
 ['student','DGF','receipt','عرض الإيصالات','وصل دفع وصولات','read'],
 ['student','DTG','calendar','عرض جدول التلميذ','جدول emploi du temps','read'],
 ['guardian','D','phone','الاتصال بالولي','اتصال هاتف','review'],
 ['guardian','D','message-circle','مراسلة الولي','رسالة','text'],
 ['guardian','D','users','عرض الأبناء','أطفال','read'],
 ['teacher','D','calendar','جدول المعلّم','جدول','read'],
 ['teacher','D','user-plus','تعيين بديل','استخلاف تعويض','review'],
 ['teacher','D','message-circle','مراسلة المعلّم','رسالة','text'],
 ['group','DT','users','عرض قائمة الفوج','تلاميذ','read'],
 ['group','DT','calendar','إضافة حصة استثنائية','حصة موعد','review'],
 ['group','D','send','إرسال إعلان','رسالة نشر','text'],
 ['group','DT','clipboard-check','أخذ الحضور','حضور غياب','review'],
 ['session','DT','clipboard-check','فتح سجل الحضور','حضور غياب','read'],
 ['session','D','circle-x','إلغاء الحصة','إلغاء','review'],
 ['session','D','calendar','تغيير موعد الحصة','جدولة','review'],
 ['session','D','user-plus','تعيين بديل للحصة','استخلاف','review'],
 ['room','DT','calendar','جدول القاعة','جدول','read'],
 ['room','DT','clock','التحقق من التوفّر','شاغرة','read'],
 ['payment','DGF','printer','إعادة طباعة الوصل','طباعة','review'],
 ['payment','DF','undo-2','تصحيح دفعة','تصحيح','review'],
 ['notice','D','eye','عرض التأكيدات','قراءة','read'],
 ['','D','user-plus','تسجيل تلميذ جديد','تسجيل إدراج','text'],
 ['','D','mail','دعوة معلّم','دعوة','text'],
 ['','D','users','إنشاء فوج','إضافة','text'],
 ['','D','send','نشر إعلان','إرسال','text'],
 ['','DTG','calendar-days','جدول الحصص','جدول emploi du temps','page'],
 ['','DTGF','message-circle','الرسائل','محادثات','page'],
 ['','DF','wallet','المالية','مدفوعات','page'],
 ['','DT','list','غيابات اليوم','غياب','page'],
 ['','DTGF','school','المدرسة','خدمات','page']
].map(([target,roles,icon,title,aliases,mode])=>({target,roles,icon,title,aliases,mode}))

const norm=s=>s.normalize('NFKC').replace(/[ً-ٰٟـ]/g,'').replace(/[أإآٱ]/g,'ا').replace(/ة/g,'ه').replace(/ى/g,'ي').trim().toLowerCase()
const tokens=s=>norm(s).split(/\s+/).filter(Boolean)
function strength(w,label,aliases=''){
 const terms=tokens(label)
 if(terms.includes(w))return 50
 if(tokens(aliases).includes(w))return 46
 if(terms.some(t=>t.startsWith(w)))return 41
 return norm(label+' '+aliases).includes(w)?30:0
}

function rank(input,{role,scene,usage},picker=null){
 const grant='DTGF'[role]
 const entities=records.filter(e=>e.roles.includes(grant))
 const actions=commands.filter(a=>a.roles.includes(grant))
 const words=tokens(input)
 const active=['D','T'].includes(grant)&&['a','b'].includes(scene)
 const profile=entities.find(e=>e.id===Number(scene)&&e.kind==='student')
 const finance=scene==='finance'&&'DF'.includes(grant)
 const habits=[
  ['تسجيل تلميذ جديد','طلب حضور الولي','تسجيل غياب','تسجيل دفعة'],
  ['فتح سجل الحضور','تسجيل غياب','إضافة ملاحظة','عرض تقدّم الحفظ'],
  ['عرض تقدّم الحفظ','مراسلة الإدارة','عرض الإيصالات','عرض جدول التلميذ'],
  ['تسجيل دفعة','عرض الإيصالات','إعادة طباعة الوصل','تصحيح دفعة']
 ][role]
 const result=[]
 function offer(a,e,values,suggested=false){
   const text=words.length?Math.round(values.reduce((sum,n)=>sum+n,0)/words.length):0
   if(words.length&&!text)return
   const complete=words.length?suggested?10:20:0
   const tier=!words.length?0:suggested?1:values.every(x=>x===50)?3:values.every(x=>x>=41)?2:1
   const attendance=a&&/الحضور|غياب/.test(a.title)
   const urgent=active&&attendance&&e?.group===scene?5:0
   const context=(e&&profile===e)||(active&&e?.group===scene)||(finance&&a&&['wallet','receipt','printer'].includes(a.icon))?15:0
   const index=habits.indexOf(a?.title)
   const frequency=usage&&index>=0?10-index*2:0
   const scores=[text,complete,context,frequency,urgent]
   result.push({a,e,tier,scores,total:scores.reduce((x,y)=>x+y),type:!a?'record':a.mode==='page'?'page':'action'})
 }
 if(words.length||picker)for(const e of entities){
   if(picker&&picker.target!==e.kind)continue
   const values=words.map(w=>strength(w,e.name,kinds[e.kind]))
   if(values.every(Boolean))offer(null,e,values)
 }
 if(!picker)for(const a of actions){
   const verbs=words.map(w=>strength(w,a.title,a.aliases))
   const targets=entities.filter(e=>e.kind===a.target)
   if(a.target&&!targets.length)continue
   if(verbs.every(Boolean)){
     const contextual=targets.find(e=>e===profile)||
       (active&&['session','group'].includes(a.target)&&targets.find(e=>e.group===scene))
     offer(a,contextual,verbs)
     continue
   }
   for(const e of targets){
     const names=words.map(w=>strength(w,e.name))
     if(!names.some(Boolean))continue
     const values=verbs.map((v,i)=>Math.max(v,names[i]))
     if(!values.every(Boolean))continue
     // Name-only suggestions follow records. Combined queries require both parts.
     offer(a,e,verbs.some(Boolean)?values:names.map(n=>Math.min(n,39)),!verbs.some(Boolean))
   }
 }
 return result.sort((x,y)=>y.tier-x.tier||y.total-x.total||Number(!!x.a)-Number(!!y.a))
}
