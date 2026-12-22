package probe;

import jakarta.annotation.Priority;
import jakarta.annotation.PreDestroy;
import jakarta.decorator.Decorator;
import jakarta.decorator.Delegate;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Any;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.Stereotype;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
import jakarta.inject.Singleton;
import jakarta.inject.Qualifier;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

@WebServlet("/*")
public class ServletDecoratorProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Special {}

    public interface Message { String text(); }

    public interface ProductView { String value(); }
    public static class Product implements ProductView {
        public String value() { return "product"; }
    }
    @Dependent public static class Maker {
        @Produces @ApplicationScoped Product produce() { return new Product(); }
        @Produces @Special ProductView field = new Product();
    }
    @Decorator @Priority(30) public static class ProductDecorator implements ProductView {
        @Inject @Delegate @Any ProductView next;
        public String value() { return "wrapped(" + next.value() + ")"; }
    }

    public static class PlainBase implements Message {
        int calls;
        public String text() { return "plain" + ++calls; }
    }

    @Dependent public static class Plain extends PlainBase {
        int destroyed;
        @PreDestroy void release() { destroyed++; }
        public String self() { return text(); }
        public String other(Plain value) { return value.text(); }
    }

    @ApplicationScoped @Special public static class Shared implements Message {
        int calls;
        public String text() { return "shared" + ++calls; }
        public String local() { return "shared" + calls; }
        public String self() { return text(); }
    }

    @Dependent public static class Label {
        public String prefix() { return "constructor"; }
    }

    @Decorator @Priority(10) public static class Outer implements Message {
        @Inject @Delegate @Any private Message next;
        int count;
        public String text() { return "field" + ++count + "(" + next.text() + ")"; }
    }

    @Decorator @Priority(20) public static class Inner implements Message {
        private final Message next;
        private final Label label;
        @Inject public Inner(Label label, @Delegate @Special Message next) {
            this.label = label;
            this.next = next;
        }
        public String text() { return label.prefix() + "(" + next.text() + ")"; }
    }

    @Decorator public static class XmlEnabled implements Message {
        private Message next;
        @Inject void set(@Delegate @Any Message next) { this.next = next; }
        public String text() { return "xml(" + next.text() + ")"; }
    }

    @Decorator public static class Disabled implements Message {
        @Inject @Delegate Message next;
        public String text() { return "disabled"; }
    }

    public interface Codec<T> { String kind(); }

    @Dependent public static class Words implements Codec<String> {
        public String kind() { return "words"; }
    }

    @Dependent public static class Numbers implements Codec<Integer> {
        public String kind() { return "numbers"; }
    }

    @Decorator @Priority(30) public static class WordDecorator implements Codec<String> {
        @Inject @Delegate Codec<String> words;
        public String kind() { return "only(" + words.kind() + ")"; }
    }

    public interface Accumulator {
        void add(long n);
        long total(double factor);
    }

    public interface Stats extends Accumulator {
        String label(String prefix);
    }

    public interface Info { String info(); }

    @Decorator @Priority(45) public static class InfoDecorator implements Info {
        @Inject @Delegate Info next;
        public String info() { return "info(" + next.info() + ")"; }
    }

    @ApplicationScoped public static class Counter implements Stats, Info {
        public String info() { return "count=" + count; }
        long count;
        public void add(long n) { count += n; }
        public long total(double factor) { return (long)(count * factor); }
        public String label(String prefix) { return prefix + count; }
    }

    @Decorator @Priority(40) public abstract static class StatsField implements Stats {
        @Inject @Delegate private Stats next;
        public String label(String prefix) { return "field(" + next.label(prefix) + ")"; }
        public abstract long total(double factor);
    }

    @Decorator @Priority(50) public abstract static class StatsConstructor implements Stats {
        private final Stats next;
        @Inject public StatsConstructor(@Delegate Stats next) { this.next = next; }
        public void add(long n) { next.add(n + 1); }
    }

    @Decorator @Priority(60) public abstract static class StatsInitializer implements Stats {
        private Stats next;
        @Inject void init(@Delegate Stats next) { this.next = next; }
        public long total(double factor) { return next.total(factor) + 3; }
    }

    public interface Stamp { String mark(); }

    @Stereotype @Retention(RetentionPolicy.RUNTIME) @Target(ElementType.TYPE)
    public @interface Managed {}

    @Managed @Singleton public static class Seal implements Stamp {
        int calls;
        public String mark() { return "seal" + ++calls; }
    }

    @Decorator @Priority(70) public static class Border implements Stamp {
        @Inject @Delegate Stamp next;
        public String mark() { return "[" + next.mark() + "]"; }
    }

    @Inject Plain direct;
    @Inject Instance<Plain> nextPlain;
    @Inject Stamp stamp;
    @Inject Product product;
    @Inject ProductView view;
    @Inject @Special Provider<ProductView> producedField;
    @Inject Seal seal;
    @Inject Stats stats;
    @Inject Counter counter;
    @Inject Info info;
    @Inject @Special Shared app;
    @Inject @Special Provider<Shared> appProvider;
    @Inject Provider<Stats> statsProvider;
    @Inject Codec<Integer> numbers;
    @Inject Codec<String> words;
    @Inject Message plain;
    @Inject Provider<Message> fresh;
    @Inject @Special Message shared;
    @Inject @Special Provider<Message> same;

    public String result() {
        if (product != view || !"product".equals(product.value())
                || !"product".equals(view.value()) || !"product".equals(producedField.get().value()))
            throw new AssertionError("producer results must not be decorated automatically");
        boolean metadata = Decorator.class.isAnnotationPresent(Stereotype.class)
            && Decorator.class.getAnnotation(Target.class).value()[0] == ElementType.TYPE
            && Delegate.class.getAnnotation(Retention.class).value() == RetentionPolicy.RUNTIME
            && Delegate.class.getAnnotation(Target.class).value()[1] == ElementType.PARAMETER;
        if (app != shared || appProvider.get() != app || stats != counter || info != counter)
            throw new AssertionError("client proxy identity");
        if (stamp != seal || !(plain instanceof Plain) || plain == direct)
            throw new AssertionError("pseudo-scope identity");
        direct.calls = 10;
        Plain another = nextPlain.get();
        counter.add(4L);
        String result = metadata + " " + plain.text() + " " + fresh.get().text() + " "
            + shared.text() + " " + same.get().text() + " " + words.kind() + " " + numbers.kind()
            + " " + statsProvider.get().label("n=") + " " + stats.total(2.0)
            + " " + info.info() + " " + counter.info()
            + " " + app.text() + " " + app.local() + " " + app.self()
            + " " + direct.text() + " " + direct.self() + ":" + direct.calls
            + " " + direct.other(another) + ":" + another.calls
            + " " + stamp.mark() + " " + seal.mark() + ":" + seal.calls;
        nextPlain.destroy(another);
        if (another.destroyed != 1 || direct.destroyed != 0)
            throw new AssertionError("wrong dependent released");
        return result;
    }

    protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().print(result());
    }
}
