import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.inject.Singleton;
import jakarta.inject.Provider;
import jakarta.inject.Qualifier;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

class InjectionBase<T, U> extends HttpServlet {
    @Inject protected T direct;
    @Inject protected Provider<U> lazy;
    protected U viaMethod;
    @Inject void bind(U value) { viaMethod = value; }

    @Inject protected ServletInjectionProbe.Counter inherited;
    protected int initialized;

    @Inject void prepare(ServletInjectionProbe.Counter counter) {
        if (inherited == counter) initialized = counter.next();
    }
}

class InjectionMiddle<X> extends InjectionBase<ServletInjectionProbe.Codec<X>,
        ServletInjectionProbe.Codec<java.util.List<X>>> {}

@WebServlet("/*")
public class ServletInjectionProbe extends InjectionMiddle<String> {
    interface Codec<T> { String id(); }
    interface Batch<X> extends Codec<java.util.List<X>> {}
    public abstract static class BatchBase<E> implements Batch<E> {}
    @Named("simpleText")
    public static class Text implements Codec<String> {
        public String id() { return "text"; }
    }
    public static class Number implements Codec<Integer> {
        public String id() { return "number"; }
    }
    public static class Texts extends BatchBase<String> {
        public String id() { return "texts"; }
    }
    public static class Numbers extends BatchBase<Integer> {
        public String id() { return "numbers"; }
    }

    public static class Holder<T> {
        private final Codec<T> single;
        private final Provider<Codec<java.util.List<T>>> batch;

        @Inject public Holder(Codec<T> single, Provider<Codec<java.util.List<T>>> batch) {
            this.single = single;
            this.batch = batch;
        }

        String ids() { return single.id() + ":" + batch.get().id(); }
    }

    @Inject private Codec<? extends CharSequence> characters;
    @Inject private Provider<Codec<? extends java.lang.Number>> numeric;
    @Inject private Codec<? super java.util.ArrayList<Integer>> acceptsNumbers;
    @Inject private Provider<Codec<? extends java.util.Collection<String>>> textCollection;
    @Inject @Named("simpleText") private Codec<?> anyText;
    @Inject private Holder<String> textHolder;
    @Inject private Provider<Holder<Integer>> numberHolder;
    @Inject private Codec<Integer> integerCodec;
    @Inject private Provider<Codec<java.util.List<Integer>>> integers;

    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Channel {
        String region() default "main";
        int[] lanes() default {1, 2};
    }

    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Primary {}

    interface Label { String text(); }
    @Named("left") @Channel @Primary
    public static class Left implements Label {
        public String text() { return "L"; }
    }
    @Named("right") @Channel(lanes = {2, 1}) @Primary
    public static class Right implements Label {
        public String text() { return "R"; }
    }

    @Channel
    public static class Backup implements Label {
        public String text() { return "backup"; }
    }

    interface Counter { int next(); }

    public static class Ticket {
        static int created;
        final Counter owner;
        int serial;
        @Inject private Ticket(Counter owner) { this.owner = owner; }
        @PostConstruct private void init() { serial = ++created; }
    }

    @Singleton
    public static class Sequence implements Counter {
        private int value;
        final Provider<Ticket> tickets;
        @Inject private Sequence(Provider<Ticket> tickets) { this.tickets = tickets; }
        @PostConstruct private void start() { value = 40; }
        public int next() { return ++value; }
        @PreDestroy private void stop() { System.out.println("sequence released"); }
    }

    public static class Worker {
        final Counter counter;
        final Label label;
        final Provider<Codec<String>> codec;
        @Inject private Worker(Counter counter, @Named("left") Label label, Provider<Codec<String>> codec) {
            this.codec = codec;
            this.counter = counter;
            this.label = label;
        }
    }

    @Inject private Worker worker;
    @Inject @Named("right") private Label field;
    @Inject private Provider<Counter> counters;
    @Inject @Primary @Channel(lanes = {1, 2}, region = "main") private Label selected;
    @Inject @Channel(lanes = {2, 1}) private Provider<Label> secondary;
    private Provider<Label> right;
    private String labels;
    private int ready;
    private int answer;

    @Inject private void configure(Worker another, Counter counter, @Named("left") Label label,
                                   @Named("right") @Channel(lanes = {2, 1}) @Primary Provider<Label> right) {
        this.right = right;
        labels = worker.label.text() + field.text() + label.text();
        if (worker != another && worker.counter == counter && another.counter == inherited)
            ready = counter.next();
    }

    @PostConstruct private void start() { answer = inherited.next(); }

    public String result() {
        int before = Ticket.created;
        Sequence sequence = (Sequence) counters.get();
        Ticket first = sequence.tickets.get();
        Ticket second = sequence.tickets.get();
        return initialized + "/" + ready + "/" + answer + "/" + labels + "/" + right.get().text()
                + "/" + selected.text() + secondary.get().text()
                + "/" + direct.id() + "/" + lazy.get().id() + "/" + viaMethod.id()
                + "/" + integerCodec.id() + "/" + integers.get().id() + "/" + worker.codec.get().id()
                + "/" + textHolder.ids() + "/" + numberHolder.get().ids()
                + "/" + characters.id() + "/" + numeric.get().id() + "/" + acceptsNumbers.id()
                + "/" + textCollection.get().id() + "/" + anyText.id()
                + "/" + before + "/" + first.serial + "/" + second.serial
                + "/" + (sequence == inherited && counters.get() == sequence)
                + "/" + (first != second && first.owner == sequence && second.owner == sequence);
    }

    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        response.getWriter().println(result());
    }
}
