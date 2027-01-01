import tempfile,subprocess,json,os
from pathlib import Path
with tempfile.TemporaryDirectory() as root:
 def start(write):
  return subprocess.Popen(['bin/novel-mcp'+('.exe' if os.name=='nt' else ''),'--mode','read-write' if write else 'read-only'],env=dict(os.environ,NOVEL_HOME=root),stdin=subprocess.PIPE,stdout=subprocess.PIPE,encoding='utf-8')
 p=start(True)
 def rpc(method,**params):
  p.stdin.write(json.dumps(dict(id=1,method=method,params=params,jsonrpc='2.0'))+'\n')
  p.stdin.flush()
  return json.loads(p.stdout.readline())['result']
 assert 'tools' in rpc('initialize',protocolVersion='2025-06-18')['capabilities']
 assert {'get_world_snapshot','audit_memory','hybrid_search','commit_chapter'} <= {x['name'] for x in rpc('tools/list')['tools']}
 def call(tool,fail='',**args):
  r=rpc('tools/call',name=tool,arguments=args)
  body=r['content'][0]['text']
  if fail:
   assert r.get('isError') and fail in body,body
  else:
   assert not r.get('isError'),body
   return json.loads(body)
 def write(tool,**kwargs):return call(tool,**kwargs,novel_id=id)
 a=call('create_novel',request_id='test',title='长夜')
 id=a['novel_id']
 assert a==call('create_novel',request_id='test',title='长夜')
 changes=[dict(kind=k,local_id='@'+k,title=t) for k,t in [('volume','第一卷'),('chapter','第一章'),('character','林安')]]
 changes[1]['parent']='@volume'
 r=write('apply_changes',base_rev=1,request_id='plan',changes=changes)
 cid=r['created']['@chapter']
 pid=r['created']['@character']
 commit=dict(base_rev=2,request_id='write',chapter_id=cid,title='第一章',expected_version=1,body='林安走进青云宗。',summary='拜师',changes=[dict(kind='event',title='进门',source=cid,links=[pid],excerpt='进错门',fields={'属性':'位置','变为':'青云宗'})])
 write('commit_chapter',fail='INVALID_REFERENCE',**commit)
 assert write('get_records',id=cid)['data']['version']==1
 commit['changes'][0]['excerpt']='青云宗'
 r=write('commit_chapter',**commit)
 assert r==write('commit_chapter',**commit)
 write('commit_chapter',fail='IDEMPOTENCY_CONFLICT',**dict(commit,body='不一样'))
 write('commit_chapter',fail='VERSION_CONFLICT',**dict(commit,request_id='other'))
 assert write('search_text',query='青云宗')['data']['total']==2
 assert write('search_text',query='云宗')['data']['total']==2
 assert write('get_world_snapshot',chapter_id=cid,boundary='start')['data']['state']=={}
 assert write('get_world_snapshot',chapter_id=cid)['data']['state'][pid+' / 位置']['value']=='青云宗'
 assert write('analyze_change_impact',id=cid)['data']['total']==1
 assert write('get_writing_context',chapter_id=cid)['data']['complete_for_required']
 assert write('get_commit_receipt',request_id='write')['data']['book_rev']==3
 p.stdin.close();p.wait()
 p=start(False)
 call('apply_changes',fail='READ_ONLY')
 call('delete_novel',fail='READ_ONLY')
 call('restore_novel',fail='READ_ONLY')
 assert call('list_deleted_novels')==[]
 schema={x['name']:x for x in rpc('tools/list')['tools']}
 assert call('get_capabilities')['character_consistency']
 for tool in ['get_character_history','review_character_consistency']:
  assert schema[tool]['annotations']['readOnlyHint']
 assert schema['get_writing_context']['inputSchema']['properties']['character_ids']['items']['type']=='string'
 assert write('get_character_history',chapter_id=cid,id=pid)['data']['total']==0
 report=write('review_character_consistency',chapter_id=cid,draft='林安进门。',character_ids=[pid])
 assert report['book_rev']==3 and report['data']['character_count']==1
 assert write('get_records',id=cid)['data']['body']==commit['body']
 write('review_character_consistency',fail='INVALID_INPUT',chapter_id=cid,viewer_id='reader')
 assert len(call('list_novels'))==1
 p.stdin.close();p.wait()
 print('PASS MCP stdio, readonly, context, state, FTS, history, rollback, stale writes and idempotence')
