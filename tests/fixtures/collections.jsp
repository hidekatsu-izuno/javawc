<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %>
empty=${empty []}|${empty {}}|${empty [null]}|${empty {'x':null}}
static=${[1,2,3,4][2]}|${[1,2][-1]}|${[1,2][9]}|${{'x':'old','x':'new'}.x}|${{1:'n','1':'s'}[1]}
length=${f:length([1,null,'a,b',3])}|${f:length({1,1,1.0,'1',null,null})}|${f:length({'a':1,'a':2})}
list=${[param.x, 'a,b', null, 4][param.i]}|${f:length([param.x,null])}|${f:length({param.x,param.y,'a'})}
map=${{'a':param.x, 'b':param.y}[param.key]}|${{param.key:'first','a':'last'}.a}|${f:length({'a':1,param.key:2})}
nested=${[{'key':[1,param.x]},{}][0].key[1]}|${{'x':f:trim(param.x),'y':(empty param.y ? 'missing' : param.y)}[param.key]}
text=${{'a:b':'}','b,c':'{'}['a:b']}|${f:length({'a,b': ['}',','], 'c':null})}
loop=<c:forEach var="v" items="${[param.x,'a,b',param.y,4]}">[<c:out value="${v}"/>]</c:forEach>
<c:forEach var="n" begin="1" end="2"><c:set var="m" value="${{'x':'original'}}"/>${m.x}:<c:set target="${m}" property="x" value="${n}"/>${m.x}|</c:forEach>
<c:catch var="failure">${[42,1%0][0]}</c:catch>discarded=${not empty failure}
