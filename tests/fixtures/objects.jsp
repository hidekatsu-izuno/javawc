<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %>pageInitial=${f:length(pageScope)}:${pageScope['jakarta.servlet.jsp.jspSession'] == null}:${pageContext.session == null}:${pageContext.response == pageScope['jakarta.servlet.jsp.jspResponse']}
list=${empty requestScope.items}:${f:length(requestScope.items)}
map=${not empty applicationScope.labels}:${f:length(applicationScope.labels)}
text=${empty requestScope.text}:${f:length(requestScope.text)}
absent=${empty requestScope.absent}:${f:length(requestScope.absent)}:${f:join(requestScope.absent, '|')}
words=${empty requestScope.words}:${f:length(requestScope.words)}:${f:join(requestScope.words, '|')}
objects=${empty requestScope.objects}:${f:length(requestScope.objects)}:${f:join(requestScope.objects, '|')}
ints=${empty requestScope.ints}:${f:length(requestScope.ints)}:${f:join(requestScope.ints, '|')}
cursor=${empty requestScope.cursor}:${f:length(requestScope.cursor)}:${f:length(requestScope.cursor)}
enumeration=${f:length(requestScope.enumeration)}:${f:length(requestScope.enumeration)}
parameters=${empty paramValues.x}:${f:length(paramValues.x)}:${f:join(paramValues.x, '|')}
<%@ taglib prefix="core" uri="http://java.sun.com/jsp/jstl/core" %><core:set var="saved" value="${items}"/>list-copy=${f:length(saved)}:${f:length(pageScope.saved)}
<core:set var="saved" scope="request" value="${labels}"/><core:remove var="saved" scope="page"/>map-copy=${f:length(saved)}:${f:length(requestScope.saved)}
<core:set var="saved" value="${param.missing}" scope="page"/>still-request=${f:length(saved)}<core:remove var="saved"/>:cleared=${empty saved}
list-loop=<core:forEach items="${items}" var="word" varStatus="s">${s.count}=${word}:${s.last};</core:forEach>
map-loop=<core:forEach items="${labels}" var="pair">${pair.key}=${pair.value};</core:forEach>
array-loop=<core:forEach items="${ints}" var="num">[${num}]</core:forEach>
mixed-loop=<core:forEach items="${objects}" var="elem"><core:out value="${elem}" default="nil"/>;</core:forEach>
cursor-loop=<core:forEach items="${fresh}" var="item" end="0">${item}</core:forEach>|${f:length(fresh)}
enum-loop=<core:forEach items="${more}" var="one" step="2">${one}:${f:length(more)}</core:forEach>
before=${settings.title}:${settings.enabled}:${settings.count}
<core:set target="${settings}" property="title"> [<core:out value="${param.x}" default="missing"/>] </core:set><core:set target="${settings}" property="count" value="42"/><core:set target="${settings}" property="enabled" value="true"/>after=${settings.title}:${settings.enabled}:${settings.count}
<core:set target="${bag}" property="data" value="${items}"/><core:set target="${bag}" property="a.b" value="nested"/>map=${f:length(bag.data)}:${bag['a.b']}:${f:length(bag)}
<core:set target="${bag}" property="data" value="${null}"/><core:set target="${settings}" property="title" value="${param.missing}"/>removed=${bag.data == null}:${f:length(bag)}:${settings.title == null}
<core:catch var="problem">prefix<core:set target="${settings}" property="readOnly" value="ignored"/>unreachable</core:catch>caught=${not empty problem}:${settings.readOnly}
<core:set target="${settings}" property="problem" value="${pageScope.problem}"/>saved-error=${requestScope.settings.caught}
<core:set target="${settings}" property="total" value="4294967297"/><core:set target="${settings}" property="ratio" value="1.25"/><core:set target="${settings}" property="initial" value="Java"/><core:set target="${settings}" property="numbers" value="${ints}"/>typed=${settings.total}:${settings.ratio}:${settings.initial}:${f:join(settings.numbers, ',')}
indexed=${items[0]}:${requestScope.items[1]}:${words[2]}:${ints[0]}:${objects[3]}:${paramValues.x[1]}:${paramValues['x'][0]}
bounds=${items[-1] == null}:${words[8] == null}:${ints[null] == null}:${items[true]}:${words[false]}:${ints[2.5]}:${ints['2']}
keys=${keyed[1]}:${keyed['1']}:${keyed[param.k == '1' ? 'data' : param.k][0]}:${keyed[null]}:${labels['ke' += 'y']}
chain=${keyed.nested[0].count}:${requestScope['keyed'].nested[0].numbers[1+1]}:${settings.numbers[0]}:${keyed.data[0]}:${keyed.unknown.name}:${(empty items ? words : items)[0]}
computed=${param['x' += '']}:${paramValues['x' += ''][0]}:${requestScope['it' += 'ems'][0]}:${f:split('one,two', ',')[1]}
<core:forEach var="index" begin="0" end="2">[${ints[index]}:${objects[index]}:${items[index]}:${words[2-index]}]</core:forEach>
<core:catch var="badIndex">index=${items[param.i]}:${ints[param.i]}:${paramValues.x[param.i]}</core:catch>bad=${not empty badIndex}
<core:catch var="ignored">empty=${keyed.unknown[1%0]}:${missing[1%0].value}</core:catch>skipped=${empty ignored}
<core:set var="arrays" value="${paramValues}"/><core:set var="copy" value="${arrays.x}"/>before=${copy == arrays.x}:${f:join(copy, '|')}<core:set target="${settings}" property="rewrite" value="${copy}"/>after=${copy[0]}:${arrays.x[0]}:${paramValues.x[0]}:${param.x}
forward=${pageContext.request.method}:${pageContext.request.requestURI}:${pageContext.request.dispatcherType}:${pageContext.session.id == null}:${pageContext.session.creationTime == null}:${pageContext.response.status}
<core:set var="tokens" value="${f:split('a,b', ',')}"/><core:set target="${settings}" property="rewrite" value="${tokens}"/>tokens=${tokens[0]}:${f:join(tokens, '|')}:${f:split('a,b', ',')[0]}
beanAssign=${settings.count = 42; settings.count}:${requestScope.settings.enabled = true; settings.enabled}
<core:if test="${f:length(ints) gt 1}">arrayAssign=${ints[1] = '19'; ints[1] + 1}:${settings.numbers[1]}</core:if>
<core:set target="${settings}" property="${empty param.fill ? 'leftChoice' : 'rightChoice'}" value="13"/>chosen=${settings[empty param.fill ? 'leftChoice' : 'rightChoice']}:${settings[empty param.fill ? 'rightChoice' : 'leftChoice'] = 19; settings[empty param.fill ? 'rightChoice' : 'leftChoice']}
lazy=${hits=0; missing[hits=hits+1; empty param.fill ? 'leftChoice' : 'rightChoice']}:${hits}
decimal=${decimalAmount + 1}:${decimalAmount + 0.1}:${decimalAmount + '0.1'}:${decimalAmount - 5}:${decimalAmount * 3}:${decimalAmount / 3}:${decimalAmount % 3}:${-decimalAmount}
integer=${hugeInteger + 1}:${hugeInteger - 1}:${2 * hugeInteger}:${hugeInteger / 2}:${hugeInteger % 10}:${hugeInteger % 2.0}:${-hugeInteger}
wide=${hugeInteger + '1E2'}:${hugeInteger + 0.1}:${decimalAmount + hugeInteger}:${decimalAmount + 9007199254740993}:${decimalAmount + null}:${hugeInteger + ''}
compare=${decimalAmount eq 2}:${decimalAmount le 2}:${decimalAmount == '2.00'}:${hugeInteger gt 9007199254740992}:${hugeInteger eq 9007199254740992.0}:${hugeInteger eq '9007199254740993'}
<core:catch var="zeroDivision">${hugeInteger div 0}</core:catch><core:catch var="badNumber">${decimalAmount + 'bad'}</core:catch>failed=${not empty zeroDivision}:${not empty badNumber}
chars=${settings.initial+0}:${hugeInteger + lastChar}:${decimalAmount + lastChar}:${lastChar + 0.0}:${-lastChar}:${lastChar eq '-1'}:${lastChar eq 65535}
<core:catch var="wrongType">${decimalAmount + true}</core:catch><core:catch var="wrongText">${hugeInteger lt 'bad'}</core:catch>invalid=<core:set target="${settings}" property="problem" value="${wrongType}"/>${settings.failureType}:<core:set target="${settings}" property="problem" value="${wrongText}"/>${settings.failureType}:${empty wrongText.cause}:<core:set target="${settings}" property="problem" value="${badNumber}"/>${settings.failureType}
