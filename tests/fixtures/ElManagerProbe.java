import jakarta.el.*;
import java.lang.reflect.Method;
import java.util.*;

public class ElManagerProbe {
    public static String greeting() { return "hi"; }
    static final class Names extends BeanNameResolver {
        public boolean isNameResolved(String key) { return "custom".equals(key); }
        public Object getBean(String key) { return "resolver"; }
    }
    public static void main(String[] args) throws Exception {
        ELManager manager = new ELManager();
        ExpressionFactory factory = ELManager.getExpressionFactory();
        System.out.println("factory " + (factory == ELManager.getExpressionFactory()));
        StandardELContext context = manager.getELContext();
        ELResolver resolver = context.getELResolver();
        System.out.println("context " + (context == manager.getELContext()) + " "
                + (resolver == context.getELResolver()) + " " + (new ELManager().getELContext() != context));
        manager.addBeanNameResolver(new Names());
        System.out.println(resolver.getValue(context, null, "custom"));
        System.out.println(manager.defineBean("custom", "first"));
        System.out.println(manager.defineBean("custom", "second"));
        System.out.println(resolver.getValue(context, null, "custom"));
        resolver.setValue(context, null, "custom", "third");
        System.out.println(manager.defineBean("custom", null));
        System.out.println(resolver.getValue(context, null, "custom"));
        resolver.setValue(context, null, "fresh", "created");
        System.out.println(manager.defineBean("fresh", null));
        System.out.println(resolver.getValue(context, Collections.singletonMap("key", "mapped"), "key"));
        System.out.println(resolver.getValue(context, Arrays.asList("a","b"), 1));
        System.out.println(resolver.getValue(context, new int[]{7,8}, 0));
        ValueExpression value = factory.createValueExpression("v", String.class);
        manager.setVariable("x", value);
        VariableMapper vars = context.getVariableMapper();
        System.out.println("variable " + (vars.resolveVariable("x") == value) + " "
                + (vars.setVariable("x", null) == value) + " " + (vars.resolveVariable("x") == null));
        Method method = ElManagerProbe.class.getMethod("greeting");
        manager.mapFunction("lib", "name", method);
        FunctionMapper functions = context.getFunctionMapper();
        System.out.println("function " + (functions.resolveFunction("lib", "name") == method));
        manager.mapFunction("lib", "name", null);
        System.out.println("removed " + (functions.resolveFunction("lib", "name") == null));
        manager.importClass("java.util.ArrayList");
        manager.importPackage("java.util");
        manager.importStatic("java.lang.Integer.MAX_VALUE");
        ImportHandler imports = context.getImportHandler();
        System.out.println("imports " + (imports.resolveClass("ArrayList") == ArrayList.class)
                + " " + (imports.resolveClass("HashMap") == HashMap.class)
                + " " + (imports.resolveStatic("MAX_VALUE") == Integer.class));
        manager.addEvaluationListener(new EvaluationListener() {
            public void beforeEvaluation(ELContext ctx, String text) { System.out.println("before " + text); }
        });
        context.notifyBeforeEvaluation("expr");
        ELManager other = new ELManager();
        System.out.println("empty " + (other.setELContext(context) == null));
        StandardELContext wrapper = other.getELContext();
        wrapper.putContext(String.class, "shared");
        context.putContext(Integer.class, 4);
        System.out.println(context.getContext(String.class) + " " + wrapper.getContext(Integer.class));
        System.out.println("wrapper " + (wrapper != context) + " " + (wrapper.getVariableMapper() == vars)
                + " " + (wrapper.getFunctionMapper() == functions));
        other.defineBean("custom", "outer");
        System.out.println(wrapper.getELResolver().getValue(wrapper, null, "custom"));
        other.defineBean("custom", null);
        System.out.println(wrapper.getELResolver().getValue(wrapper, null, "custom"));
        System.out.println("replace " + (other.setELContext(context) == wrapper));
        StandardELContext separate = new StandardELContext(factory);
        Map<String,String> map = new HashMap<>();
        System.out.println("default " + resolver.isReadOnly(context, map, "key"));
        manager.addELResolver(new MapELResolver(true));
        System.out.println("custom " + resolver.isReadOnly(context, map, "key"));
        System.out.println("independent " + separate.getELResolver().isReadOnly(separate, map, "key"));
    }
}
