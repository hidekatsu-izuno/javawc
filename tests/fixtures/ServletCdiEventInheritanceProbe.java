package probe;

import jakarta.annotation.Priority;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.event.Event;
import jakarta.enterprise.event.NotificationOptions;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.event.ObservesAsync;
import jakarta.enterprise.inject.spi.EventMetadata;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.reflect.ParameterizedType;
import java.util.List;

@Dependent
@WebServlet("/")
public class ServletCdiEventInheritanceProbe extends HttpServlet {
    public static class Base<T> { String trace = ""; }
    public static class Intermediate<V> extends Base<V> {}
    public static class Derived<X> extends Intermediate<X> {}
    public static class Fixed extends Base<String> {}
    public static class Numbered extends Base<Integer> {}
    public interface Pair<A, B> { void append(String text); }
    public static class Reverse<X, Y> implements Pair<Y, X> {
        String trace = "";
        public void append(String text) { trace += text; }
    }
    public static class Nested<V> extends Base<List<V>> {}

    @Dependent public static class Listener {
        public void base(@Observes @Priority(10) Base<String> event) { event.trace += "B"; }

        public void derived(@Observes @Priority(20) Derived<String> event, EventMetadata metadata) {
            var type = (ParameterizedType) metadata.getType();
            if (type.getRawType() != Derived.class || type.getActualTypeArguments()[0] != String.class)
                throw new AssertionError("derived type");
            event.trace += "D";
        }

        public void async(@ObservesAsync Derived<String> event, EventMetadata metadata) {
            var type = (ParameterizedType) metadata.getType();
            if (type.getRawType() != Derived.class || type.getActualTypeArguments()[0] != String.class)
                throw new AssertionError("async derived type");
            event.trace += "A";
        }

        public void fixed(@Observes @Priority(20) Fixed event, EventMetadata metadata) {
            if (metadata.getType() != Fixed.class) throw new AssertionError("fixed type");
            event.trace += "F";
        }

        public void pair(@Observes @Priority(10) Pair<Integer, String> event) { event.append("P"); }

        public void reverse(@Observes @Priority(20) Reverse<String, Integer> event, EventMetadata metadata) {
            var type = (ParameterizedType) metadata.getType();
            if (type.getRawType() != Reverse.class || type.getActualTypeArguments()[0] != String.class
                    || type.getActualTypeArguments()[1] != Integer.class)
                throw new AssertionError("reverse type");
            event.append("R");
        }

        public void nested(@Observes Nested<String> event, EventMetadata metadata) {
            var type = (ParameterizedType) metadata.getType();
            if (type.getRawType() != Nested.class || type.getActualTypeArguments()[0] != String.class)
                throw new AssertionError("nested type");
            event.trace += "K";
        }

        public void number(@Observes Base<Integer> event) {
            if (!(event instanceof Numbered)) throw new AssertionError("wrong base");
            event.trace += "N";
        }
        public void wrongDerived(@Observes Derived<Integer> event) { throw new AssertionError("wrong derived"); }
        public void wrongReverse(@Observes Reverse<Integer, String> event) { throw new AssertionError("wrong reverse"); }
    }

    @Inject Event<Base<String>> strings;
    @Inject Event<Object> objects;
    @Inject Event<Pair<Integer, String>> pairs;
    @Inject Event<Base<List<String>>> lists;

    public String result() {
        var derived = new Derived<String>();
        var fixed = new Fixed();
        var erased = new Fixed();
        var reversed = new Reverse<String, Integer>();
        var nested = new Nested<String>();
        strings.fire(derived);
        strings.fireAsync(derived, NotificationOptions.ofExecutor(Runnable::run)).toCompletableFuture().join();
        strings.fire(fixed);
        objects.fire(erased);
        var numbered = new Numbered();
        objects.fire(numbered);
        objects.fire(erased);
        pairs.fire(reversed);
        lists.fire(nested);
        return derived.trace + "/" + fixed.trace + "/" + erased.trace + "/" + numbered.trace + "/" + reversed.trace + "/" + nested.trace;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
