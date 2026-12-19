import jakarta.el.*;
import jakarta.servlet.jsp.el.*;

public class JspElResolverProbe {
    static final class Context extends ELContext {
        public ELResolver getELResolver() { return null; }
        public FunctionMapper getFunctionMapper() { return null; }
        public VariableMapper getVariableMapper() { return null; }
    }

    static void read(ELResolver resolver, Context context, Object base, Object key) {
        context.setPropertyResolved(false);
        try {
            Object value = resolver.getValue(context, base, key);
            if (value instanceof ELClass cls) value = cls.getKlass();
            System.out.println(key + "/" + value + "/" + context.isPropertyResolved());
        } catch (PropertyNotFoundException e) {
            System.out.println(e.getMessage() + "/" + context.isPropertyResolved());
        } catch (NullPointerException e) {
            System.out.println("null/" + context.isPropertyResolved());
        }
    }

    public static void main(String[] args) {
        Context ctx = new Context();
        ImportELResolver imports = new ImportELResolver();
        ImplicitObjectELResolver implicit = new ImplicitObjectELResolver();
        ScopedAttributeELResolver scoped = new ScopedAttributeELResolver();
        NotFoundELResolver last = new NotFoundELResolver();
        for (ELResolver r : new ELResolver[]{imports, implicit, scoped, last}) {
            ctx.setPropertyResolved(false);
            System.out.println(r.getCommonPropertyType(ctx, null) + "/" + r.getCommonPropertyType(ctx, "base"));
            System.out.println(r.getType(ctx, null, "param") + "/" + ctx.isPropertyResolved());
            ctx.setPropertyResolved(false);
            System.out.println(r.isReadOnly(ctx, null, "param") + "/" + ctx.isPropertyResolved());
            ctx.setPropertyResolved(false);
            try {
                r.setValue(ctx, null, "param", "x");
                System.out.println("write/" + ctx.isPropertyResolved());
            } catch (PropertyNotWritableException e) {
                System.out.println("readonly/" + ctx.isPropertyResolved());
            } catch (NullPointerException e) {
                System.out.println("no page/" + ctx.isPropertyResolved());
            }
            try {
                r.getValue(null, null, "x");
            } catch (NullPointerException e) {
                System.out.println("no context");
            }
            read(r, ctx, "base", "String");
        }
        read(implicit, ctx, null, "pageContext");
        read(implicit, ctx, null, "requestScope");
        read(scoped, ctx, null, 1);
        read(scoped, ctx, null, "missing");
        read(imports, ctx, null, "String");
        ctx.getImportHandler().importClass("java.util.HashMap");
        read(imports, ctx, null, "HashMap");
        ctx.getImportHandler().importStatic("java.lang.Integer.MAX_VALUE");
        ctx.getImportHandler().importStatic("java.lang.Integer.valueOf");
        read(imports, ctx, null, "MAX_VALUE");
        read(imports, ctx, null, "valueOf");
        read(imports, ctx, null, "missing");
        read(last, ctx, null, "missing");
        ctx.putContext(NotFoundELResolver.class, "true");
        read(last, ctx, null, "missing");
        ctx.putContext(NotFoundELResolver.class, Boolean.TRUE);
        read(last, ctx, null, "missing");
        read(last, ctx, null, null);
    }
}
