package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Default;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.Typed;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.util.AnnotationLiteral;
import jakarta.enterprise.util.TypeLiteral;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiInstanceSelectionProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Marker {}
    public static class Mark extends AnnotationLiteral<Marker> implements Marker {}

    public interface Port<T> { String id(); }
    public interface Bridge<T> extends Port<T> {}
    public abstract static class Base<T> implements Bridge<T> {}

    @Dependent public static class Text extends Base<String> {
        public String id() { return "S"; }
    }
    @Dependent @Marker public static class Tagged extends Base<String> {
        public String id() { return "M"; }
    }
    @Dependent @Marker public static class Numbered extends Base<Integer> {
        public String id() { return "I"; }
    }
    public interface Internal {}
    @Dependent @Typed(Hidden.class) public static class Hidden extends Base<Long> implements Internal {
        public String id() { throw new AssertionError("excluded bean type"); }
    }

    public static class Box<T> {
        final String id;
        Box(String id) { this.id = id; }
    }
    @Dependent public static class Factory {
        @Produces Box<String> text() { return new Box<>("T"); }
        @Produces Box<Integer> number() { return new Box<>("N"); }
    }

    @Inject @Any Instance<Object> beans;
    @Inject BeanManager manager;

    public String result() {
        var textType = new TypeLiteral<Port<String>>() {};
        var implicit = manager.createInstance().select(textType);
        if (!implicit.isResolvable() || !"S".equals(implicit.get().id())
                || !implicit.select(Any.Literal.INSTANCE).isAmbiguous()
                || !"M".equals(implicit.select(new Mark()).get().id())
                || !implicit.select(Default.Literal.INSTANCE).isResolvable()
                || !implicit.isResolvable())
            throw new AssertionError("implicit default selection");
        var strings = beans.select(textType);
        var integers = beans.select(new TypeLiteral<Port<Integer>>() {});
        if (!strings.isAmbiguous() || !integers.isResolvable()
                || !beans.select(new TypeLiteral<Port<?>>() {}).isAmbiguous()
                || !beans.select(new TypeLiteral<Port<Long>>() {}).isUnsatisfied()
                || !beans.select(new TypeLiteral<Port<Double>>() {}).isUnsatisfied())
            throw new AssertionError("generic port resolution");
        if (!beans.select(Internal.class).isUnsatisfied() || !beans.select(Hidden.class).isResolvable())
            throw new AssertionError("restricted raw bean type");
        var plain = strings.select(Default.Literal.INSTANCE);
        var marked = strings.select(new Mark());
        var reversed = beans.select(new Mark()).select(textType);
        var textBox = beans.select(new TypeLiteral<Box<String>>() {});
        var numberBox = beans.select(new TypeLiteral<Box<Integer>>() {});
        if (!textBox.isResolvable() || !numberBox.isResolvable()
                || !beans.select(new TypeLiteral<Box<?>>() {}).isAmbiguous()
                || !beans.select(new TypeLiteral<Box<Long>>() {}).isUnsatisfied())
            throw new AssertionError("generic producer resolution");
        return plain.get().id() + "/" + integers.get().id() + "/" + marked.get().id()
                + "/" + reversed.get().id() + "/" + textBox.get().id + "/" + numberBox.get().id;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
