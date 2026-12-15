package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.spi.Annotated;
import jakarta.enterprise.inject.spi.AnnotatedCallable;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import static java.lang.annotation.RetentionPolicy.RUNTIME;

@Dependent
@WebServlet("/")
public class ServletCdiManagerTypeProbe extends HttpServlet {
    @Retention(RUNTIME)
    public @interface Mark { int value(); }

    public interface Contract {}

    public static class Parent {
        @Mark(1) protected long inherited;
        @Mark(2) public long count() { return inherited; }
    }

    // No bean-defining annotation. The container must still expose this type.
    @Mark(3)
    public static class Plain extends Parent implements Contract {
        @Mark(4) private String name;
        @Mark(5) public Plain(@Mark(6) String name) { this.name = name; }
        @Mark(7) public String text(int index, @Mark(8) String suffix) { return name + suffix; }
    }

    @Inject BeanManager manager;

    private int mark(Annotated site) {
        if (!site.isAnnotationPresent(Mark.class)) throw new AssertionError("missing marker");
        return site.getAnnotation(Mark.class).value();
    }

    private void parameter(AnnotatedCallable<?> callable, int index, int value) {
        var parameters = callable.getParameters();
        if (parameters.size() != index + 1) throw new AssertionError("parameter count");
        var parameter = parameters.get(index);
        if (parameter.getPosition() != index || parameter.getDeclaringCallable() != callable
                || parameter.getBaseType() != String.class || mark(parameter) != value)
            throw new AssertionError("parameter metadata");
    }

    public String result() {
        var type = manager.createAnnotatedType(Plain.class);
        if (type.getJavaClass() != Plain.class || type.getBaseType() != Plain.class || mark(type) != 3)
            throw new AssertionError("plain type");
        var closure = type.getTypeClosure();
        if (closure.size() != 4 || !closure.contains(Plain.class) || !closure.contains(Parent.class)
                || !closure.contains(Contract.class) || !closure.contains(Object.class))
            throw new AssertionError("type closure");

        int fields = 0;
        for (var field : type.getFields()) {
            if (field.isStatic()) throw new AssertionError("static field");
            if (mark(field) == 1 && field.getDeclaringType().getJavaClass() == Plain.class
                    && field.getJavaMember().getDeclaringClass() == Parent.class
                    && field.getJavaMember().getName().equals("inherited") && field.getBaseType() == long.class)
                fields |= 1;
            if (mark(field) == 4 && field.getDeclaringType().getJavaClass() == Plain.class
                    && field.getJavaMember().getName().equals("name") && field.getBaseType() == String.class)
                fields |= 2;
        }
        if (fields != 3 || type.getFields().size() != 2) throw new AssertionError("fields");

        int methods = 0;
        for (var method : type.getMethods()) {
            if (mark(method) == 2 && method.getDeclaringType().getJavaClass() == Plain.class
                    && method.getJavaMember().getDeclaringClass() == Parent.class
                    && method.getJavaMember().getName().equals("count") && method.getBaseType() == long.class)
                methods |= 1;
            if (mark(method) == 7 && method.getDeclaringType().getJavaClass() == Plain.class
                    && method.getJavaMember().getName().equals("text") && method.getBaseType() == String.class) {
                parameter(method, 1, 8);
                methods |= 2;
            }
        }
        if (methods != 3 || type.getMethods().size() != 2) throw new AssertionError("methods");

        if (type.getConstructors().size() != 1) throw new AssertionError("constructor count");
        var constructor = type.getConstructors().iterator().next();
        if (constructor.getBaseType() != Plain.class || mark(constructor) != 5)
            throw new AssertionError("constructor");
        parameter(constructor, 0, 6);
        return "type closure fields methods constructors parameters";
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
