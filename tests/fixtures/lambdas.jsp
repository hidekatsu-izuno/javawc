<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %><%@ taglib prefix="f" uri="jakarta.tags.functions" %>
zero=${(() -> 7)()}|one=${(x -> x + 2)(3)}|two=${((x,y) -> x * 10 + y)(3,4)}
nested=${(x -> (y -> x+y)(2))(1)}|${(x -> (x -> x+1)(5)+x)(2)}
text=${(x -> f:trim(x))(param.x)}:${(x -> empty x ? 'absent' : x)(param.x)}:${(x -> x)('),}')}
member=${(x -> x.key)({'key':'ok'})}:${(x -> x[1])(['x',param.x])}
<c:set var="x" value="page"/><c:set var="bias" value="3"/>scope=${(x -> x + bias)(10)}:${x}
loop=<c:forEach var="i" begin="1" end="2">[${(x -> i == 1 ? x + i : x * i)(3)}]</c:forEach>
once=${counter = 1; (x -> x+x)(counter=counter+1)}:${counter}
<c:catch var="failed">${((a,b) -> a)(1,1%0)}</c:catch>unused=${not empty failed}
extra=${(x -> x)(2,3)}|shadow=${((x,x) -> x)(1,2)}|list=${(x -> [x,x])(2)[1]}
<c:catch var="missing">${((x,y) -> x+y)(1)}</c:catch>missing=${not empty missing}:${false and ((x,y) -> x+y)(1)}
<c:catch var="partial">${((x,y) -> x+y)(counter=counter+1)}</c:catch>partial=${not empty partial}:${counter}
