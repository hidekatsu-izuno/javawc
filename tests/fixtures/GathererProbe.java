import java.util.stream.Gatherer;
import java.util.stream.Gatherers;
import java.util.stream.Stream;
import java.util.stream.Gatherer.Downstream;
import java.util.stream.Gatherer.Integrator;

public class GathererProbe {
    static int visited;
    static int finished;

    static void standard() {
        var fold = Gatherers.<Integer, Integer>fold(() -> 10, Integer::sum);
        var scan = Gatherers.<Integer, Integer>scan(() -> 10, Integer::sum);
        System.out.println(Stream.<Integer>empty().gather(fold).toList());
        System.out.println(Stream.<Integer>empty().gather(scan).toList());
        System.out.println(Stream.of(2, 3, 5).gather(fold).toList());
        System.out.println(Stream.of(2, 3, 5).gather(scan).toList());
        System.out.println(Stream.iterate(1, n -> n + 1).gather(scan).limit(4).toList());
        for (int width : new int[]{1, 2, 3, 5, 7}) {
            var fixed = Gatherers.<String>windowFixed(width);
            var sliding = Gatherers.<String>windowSliding(width);
            System.out.println(Stream.<String>empty().gather(fixed).toList());
            System.out.println(Stream.<String>empty().gather(sliding).toList());
            System.out.println(Stream.of("A", null, "B", "C", "D").gather(fixed).toList());
            System.out.println(Stream.of("A", null, "B", "C", "D").gather(sliding).toList());
        }
        try {
            Stream.of(1, 2).gather(Gatherers.windowFixed(3)).findFirst().get().add(3);
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        try { Gatherers.windowFixed(0); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { Gatherers.windowSliding(-1); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { Gatherers.scan(null, (s, n) -> n); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { Gatherers.fold(() -> 0, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
    }

    public static void main(String[] args) {
        standard();
        Integrator.Greedy<Void, Integer, Integer> twice =
                Integrator.ofGreedy((state, n, out) -> out.push(n) && out.push(-n));
        System.out.println(Integrator.of(twice) == twice);
        System.out.println(Integrator.of(null) == null);
        Downstream<Integer> dest = n -> n > 0;
        System.out.println(dest.isRejecting());
        System.out.println(twice.integrate(null, 3, dest));
        Gatherer<Integer, Void, Integer> seq = Gatherer.ofSequential(twice);
        System.out.println(seq.integrator() == twice);
        System.out.println(seq.initializer() == (Object) Gatherer.defaultInitializer());
        System.out.println(seq.initializer() == (Object) seq.finisher());
        System.out.println(seq.initializer().get() == null);
        System.out.println(seq.combiner() == (Object) Gatherer.defaultCombiner());
        try {
            seq.combiner().apply(null, null);
        } catch (UnsupportedOperationException e) {
            System.out.println(e.getMessage());
        }
        try {
            Gatherer.ofSequential(null);
        } catch (NullPointerException expected) {
            System.out.println("null integrator");
        }
        System.out.println(Gatherer.of(twice).combiner().apply(null, null) == null);
        Gatherer<Integer, Void, Integer> custom = () -> twice;
        System.out.println(custom.finisher() == seq.finisher());
        System.out.println(Stream.of(1, 2, 3).gather(custom).toList());
        System.out.println(Stream.of(1, 2).gather(Gatherer.of(twice, (s, out) -> out.push(7))).toList());
        System.out.println(Stream.of(3, 4).gather(Gatherer.ofSequential(twice, (s, out) -> out.push(null))).toList());

        Gatherer<Integer, int[], Integer> sums = Gatherer.ofSequential(
                () -> new int[1],
                (state, n, out) -> {
                    visited++;
                    state[0] += n;
                    if (n % 2 == 0) out.push(state[0]);
                    return n < 4;
                },
                (state, out) -> {
                    finished++;
                    out.push(-state[0]);
                    out.push(99);
                });
        Stream<Integer> stream = Stream.of(1, 2, 3, 4, 5).gather(sums);
        System.out.println(visited);
        System.out.println(stream.toList());
        System.out.println(visited + "/" + finished);
        System.out.println(Stream.<Integer>empty().gather(sums).toList());
        System.out.println(finished);
        System.out.println(Stream.iterate(1, n -> n + 1).gather(seq).limit(5).toList());
        Gatherer<Integer, int[], Integer> count = Gatherer.ofSequential(
                () -> new int[1], (s, n, out) -> out.push(++s[0]));
        System.out.println(Stream.of(1, 2, 3).gather(count).gather(seq).toList());
        Gatherer<Integer, int[], Integer> parallel = Gatherer.of(
                () -> new int[1], (s, n, out) -> { s[0] += n; return true; },
                (a, b) -> new int[]{a[0] + b[0]}, (s, out) -> out.push(s[0]));
        System.out.println(parallel.combiner().apply(new int[]{3}, new int[]{5})[0]);
        System.out.println(Stream.of(1, 2, 3).parallel().gather(parallel).toList());
    }
}
