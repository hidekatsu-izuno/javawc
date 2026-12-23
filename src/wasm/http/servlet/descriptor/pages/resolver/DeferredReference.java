// WARs with application resolvers must give them the opportunity to intercept
// both variable resolution and indexed reads and writes.
package javawc.pages;

import jakarta.el.ValueExpression;
import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.jstl.core.IndexedValueExpression;

final class DeferredReference {
    static ValueExpression source(PageContext page, String expression, String root, String key) {
        return DeferredLoop.dynamic(page, expression);
    }

    static ValueExpression indexed(ValueExpression source, int index) {
        return new IndexedValueExpression(source, index);
    }
}
