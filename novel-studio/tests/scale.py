"""Test a 3.5 million character draft. No real user data is opened."""
import os, tempfile, subprocess, json,time
with tempfile.TemporaryDirectory() as root:
 def run(tool, **args):
  t=time.monotonic()
  data=json.loads(subprocess.check_output(['target/release/examples/ui_test_host'+('.exe' if os.name=='nt' else '')],env=dict(os.environ,NOVEL_HOME=root+'/studio-ui-scale'),input=json.dumps(dict(name=tool,args=args),ensure_ascii=False).encode()))
  print(tool,round(time.monotonic()-t,3),flush=True)
  return data
 book=run('create_novel',title='长篇测试',request_id='first')['novel_id']
 def api(name,**args):return run(name,novel_id=book,**args)
 data=api('apply_changes',request_id='chapters',base_rev=1,changes=[dict(kind='chapter',title=f'第{i+1}章',body=(str(i)+'山海辽阔，星河漫漫。'*350)[:3500]) for i in range(1000)])
 assert api('get_writing_tasks')['data']['words']==3500000
 assert api('search_text',query='星河')['data']['total']==1000
 assert api('search_text',query='星河漫漫')['data']['total']==1000
 assert api('get_writing_context',chapter_id=data['saved'][-1]['id'])['data']['complete_for_required']
 assert len(api('index')['data'])==1001
 api('apply_changes',changes=[dict(id=data['saved'][0]['id'],expected_version=1,title='归来')],request_id='update',base_rev=2)
 path=api('backup')
 clone=api('restore_backup',file=os.path.basename(path))
 assert clone!=book
 assert run('get_writing_tasks',novel_id=clone)['data']['words']==3500000
 assert len(open(api('export',markdown=True),encoding='utf-8').read())>3500000
 print('PASS 1000 chapters, backup, recovery and Markdown export')
