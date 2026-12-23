// Compiled once for a WAR containing deferred JSTL loop variables.
package javawc.pages;

import jakarta.el.ELContext;
import jakarta.el.ExpressionFactory;
import jakarta.el.ValueExpression;
import jakarta.el.VariableMapper;
import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.jstl.core.IndexedValueExpression;
import jakarta.servlet.jsp.jstl.core.IteratedExpression;
import jakarta.servlet.jsp.jstl.core.IteratedValueExpression;

final class DeferredLoop {
    private final String name;
    private final VariableMapper variables;
    private final ValueExpression previous;
    private final ValueExpression source;
    private final IteratedExpression iterated;
    final Object cursor;

    DeferredLoop(PageContext page, String name, ValueExpression expression, String delimiters) {
        this.name = name;
        ELContext context = page.getELContext();
        variables = context.getVariableMapper();
        previous = variables.resolveVariable(name);
        source = expression;
        Object items = source.getValue(context);
        if (delimiters == null) delimiters = ",";
        else if (items != null) items = items.toString();
        if (items != null && (items.getClass().isArray() || items instanceof java.util.List)) {
            iterated = null;
        } else {
            iterated = new IteratedExpression(source, delimiters);
        }
        if (items instanceof String) {
            cursor = new java.util.StringTokenizer((String) items, delimiters);
        } else if (items instanceof java.util.Map) {
            cursor = ((java.util.Map) items).entrySet().iterator();
        } else if (items instanceof java.util.Collection) {
            cursor = ((java.util.Collection) items).iterator();
        } else {
            cursor = items;
        }
    }

    // Keep the generic parser unreachable when all references are known.
    static ValueExpression dynamic(PageContext page, String expression) {
        return ExpressionFactory.newInstance().createValueExpression(
                page.getELContext(), expression, Object.class);
    }

    static Object evaluate(PageContext page, String expression) {
        return dynamic(page, expression).getValue(page.getELContext());
    }

    static ValueExpression fixed(PageContext page, String expression, String root, String key) {
        return DeferredReference.source(page, expression, root, key);
    }

    void bindFixed(int index) {
        ValueExpression item;
        if (iterated == null) {
            item = DeferredReference.indexed(source, index);
        } else {
            item = new IteratedValueExpression(iterated, index);
        }
        variables.setVariable(name, item);
    }

    void bind(int index) {
        ValueExpression item;
        if (iterated == null) {
            item = new IndexedValueExpression(source, index);
        } else {
            item = new IteratedValueExpression(iterated, index);
        }
        variables.setVariable(name, item);
    }

    void restore() {
        variables.setVariable(name, previous);
    }

    static void assign(Object value, PageContext page, String name) {
        ELContext context = page.getELContext();
        ValueExpression variable = context.getVariableMapper().resolveVariable(name);
        if (variable != null) {
            variable.setValue(context, value);
        } else {
            int scope = page.getAttributesScope(name);
            if (scope == 0) scope = PageContext.PAGE_SCOPE;
            page.setAttribute(name, value, scope);
        }
    }

    static Object lookup(PageContext page, String name) {
        ELContext context = page.getELContext();
        ValueExpression variable = context.getVariableMapper().resolveVariable(name);
        if (variable != null) return variable.getValue(context);
        return page.findAttribute(name);
    }
}
