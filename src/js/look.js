/* NapZip — applies colors and motion before the page paints, so nothing flickers */
(function(){var r=document.documentElement;try{
  var g=function(k,d){var v=localStorage.getItem('nz.'+k);return v==null?d:JSON.parse(v)};
  var t=g('look','auto'),m=g('motion','auto');
  var dark=t==='auto'?matchMedia('(prefers-color-scheme: dark)').matches:t==='dark';
  r.dataset.theme=dark?'dark':'light';
  if(m==='calm'||(m==='auto'&&matchMedia('(prefers-reduced-motion: reduce)').matches))r.classList.add('calm');
}catch(e){r.dataset.theme='dark'}})();
