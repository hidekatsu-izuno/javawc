<%@ page contentType="text/plain;charset=UTF-8" session="false" %><%@ taglib prefix="c" uri="jakarta.tags.core" %>
stored=${twice = x -> x+x; twice(2)}:${twice(7)}
returned=${adder = x -> y -> x+y; plusTwo = adder(2); plusThree = adder(3); plusTwo(9)}:${plusThree(9)}:${plusTwo(1)}
chain=${adder(3)(4)}:${(x -> y -> x+y)(2)(4)}:${(x -> (y -> x+y))(5)(6)}
scope=${bias = 1; addBias = x -> x+bias; bias = 5; addBias(3)}
higher=${((fn,x) -> fn(x))(n -> n+2,3)}
empty=${zero = () -> 7; zero}:${identity = x -> x; empty identity(null)}
<c:set var="format" value="${x -> (empty param.x ? 'missing' : param.x) += x}"/>dynamic=${format('!')}
shadow=${(x -> (x=3; x))(1)}:${x}
<c:catch var="error">${twice()}</c:catch>missing=${not empty error}
<c:catch var="bad">${number = 1; number(2)}</c:catch>invalid=${not empty bad}
nested=${triple = x -> y -> z -> x+y+z; triple(2)(3)(4)}:${hold = x -> () -> x; hold(8)()}:${factory = () -> n -> n+2; factory()(3)}
