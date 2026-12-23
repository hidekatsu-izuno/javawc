// Fixed JSTL references only need the built-in scope, map and index resolvers.
// Keep calls concrete so bean introspection stays out of the generated page.
package javawc.pages;

import jakarta.el.ArrayELResolver;
import jakarta.el.ELContext;
import jakarta.el.ListELResolver;
import jakarta.el.MapELResolver;
import jakarta.el.ValueExpression;
import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.el.ImplicitObjectELResolver;
import jakarta.servlet.jsp.el.ScopedAttributeELResolver;

final class DeferredReference extends ValueExpression {
    private static final long serialVersionUID = 1L;
    private static final ArrayELResolver arrays = new ArrayELResolver();
    private static final ListELResolver lists = new ListELResolver();
    private static final MapELResolver maps = new MapELResolver();
    private static final ScopedAttributeELResolver scopes = new ScopedAttributeELResolver();
    private static final ImplicitObjectELResolver implicit = new ImplicitObjectELResolver();

    private final String expression;
    private final String root;
    private final Object key;
    private final ValueExpression mapped;

    private DeferredReference(String expression, String root, Object key, ValueExpression mapped) {
        this.expression = expression;
        this.root = root;
        this.key = key;
        this.mapped = mapped;
    }

    // Capture the enclosing mapping before installing a loop variable of the same name.
    static ValueExpression source(PageContext page, String expression, String root, String key) {
        return new DeferredReference(expression, root, key,
                page.getELContext().getVariableMapper().resolveVariable(root));
    }

    static ValueExpression indexed(ValueExpression source, int index) {
        return new DeferredReference(source.getExpressionString(), null, Integer.valueOf(index), source);
    }

    private Object base(ELContext context) {
        Object value;
        if (mapped != null) value = mapped.getValue(context);
        else value = implicit.getValue(context, null, root);
        context.setPropertyResolved(false);
        return value;
    }

    public Object getValue(ELContext context) {
        if (key == null) {
            if (mapped != null) return mapped.getValue(context);
            return scopes.getValue(context, null, root);
        }
        Object value = base(context);
        if (value == null) return null;
        if (root != null) return maps.getValue(context, value, key);
        if (value instanceof java.util.List) return lists.getValue(context, value, key);
        return arrays.getValue(context, value, key);
    }

    public void setValue(ELContext context, Object item) {
        if (key == null) {
            if (mapped != null) mapped.setValue(context, item);
            else scopes.setValue(context, null, root, item);
            return;
        }
        Object value = base(context);
        if (value == null) return;
        if (root != null) maps.setValue(context, value, key, item);
        else if (value instanceof java.util.List) lists.setValue(context, value, key, item);
        else arrays.setValue(context, value, key, item);
    }

    public boolean isReadOnly(ELContext context) {
        if (key == null) {
            if (mapped != null) return mapped.isReadOnly(context);
            return scopes.isReadOnly(context, null, root);
        }
        Object value = base(context);
        if (value == null) return true;
        if (root != null) return maps.isReadOnly(context, value, key);
        if (value instanceof java.util.List) return lists.isReadOnly(context, value, key);
        return arrays.isReadOnly(context, value, key);
    }

    public Class<?> getType(ELContext context) {
        if (key == null) {
            if (mapped != null) return mapped.getType(context);
            return scopes.getType(context, null, root);
        }
        Object value = base(context);
        if (value == null) return null;
        if (root != null) return maps.getType(context, value, key);
        if (value instanceof java.util.List) return lists.getType(context, value, key);
        return arrays.getType(context, value, key);
    }

    public Class<?> getExpectedType() { return Object.class; }
    public boolean isLiteralText() { return false; }
    public String getExpressionString() { return expression; }
    public boolean equals(Object other) {
        if (!(other instanceof DeferredReference)) return false;
        DeferredReference ref = (DeferredReference)other;
        return expression.equals(ref.expression) && java.util.Objects.equals(key, ref.key)
                && java.util.Objects.equals(mapped, ref.mapped);
    }
    public int hashCode() { return expression.hashCode(); }
}
