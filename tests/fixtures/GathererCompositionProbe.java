import java.util.ArrayList;
import java.util.stream.Gatherer;
import java.util.stream.Gatherer.Integrator;
import java.util.stream.Gatherers;
import java.util.stream.Stream;

public class GathererCompositionProbe {
    static int lookups;

    static <A> void combine(Gatherer<Integer, A, Integer> gatherer) {
        var output = new ArrayList<Integer>();
        A first = gatherer.initializer().get();
        A second = gatherer.initializer().get();
        gatherer.integrator().integrate(first, 2, output::add);
        gatherer.integrator().integrate(second, 5, output::add);
        A joined = gatherer.combiner().apply(first, second);
        gatherer.finisher().accept(joined, output::add);
        System.out.println(output);
    }

    static <A> void inspect(Gatherer<Integer, A, Integer> gatherer) {
        System.out.println(gatherer.initializer() == (Object) Gatherer.defaultInitializer());
        System.out.println(gatherer.integrator() instanceof Integrator.Greedy);
        System.out.println(gatherer.combiner() == (Object) Gatherer.defaultCombiner());
        System.out.println(gatherer.finisher() == (Object) Gatherer.defaultFinisher());
        A state = gatherer.initializer().get();
        System.out.println(gatherer.integrator().integrate(state, 3, n -> false));
    }

    public static void main(String[] args) {
        Gatherer<Integer, Void, Integer> plus = Gatherer.of(
                Integrator.ofGreedy((s, n, out) -> out.push(n + 1)));
        Gatherer<Integer, Void, Integer> twice = Gatherer.ofSequential(
                Integrator.ofGreedy((s, n, out) -> out.push(n * 2)));
        Gatherer<Integer, Void, Integer> custom = () -> {
            lookups++;
            return (s, n, out) -> out.push(n - 1);
        };
        var lazy = custom.andThen(plus);
        System.out.println(lookups);
        System.out.println(lazy.integrator() == lazy.integrator());
        System.out.println(lookups);
        inspect(lazy);
        System.out.println(lookups);
        inspect(plus.andThen(plus));
        inspect(plus.andThen(twice));
        try {
            custom.andThen(null);
        } catch (NullPointerException e) {
            System.out.println("null");
        }
        var sum = Gatherers.<Integer, Integer>fold(() -> 0, Integer::sum);
        var running = Gatherers.<Integer, Integer>scan(() -> 0, Integer::sum);
        var chain = plus.andThen(running).andThen(twice).andThen(sum);
        System.out.println(Stream.of(1, 2, 3).gather(chain).toList());
        System.out.println(Stream.of(2).gather(chain).toList());
        System.out.println(Stream.<Integer>empty().gather(sum.andThen(plus)).toList());
        System.out.println(Stream.of(3, 4, 5).gather(sum.andThen(running).andThen(sum)).toList());
        System.out.println(Stream.of(1, 2, 3).gather(plus.andThen(Gatherers.windowFixed(2))).toList());

        Gatherer<Integer, Void, Integer> emit = Gatherer.ofSequential(
                (s, n, out) -> {
                    System.out.println("input " + n);
                    System.out.println(out.push(n));
                    System.out.println(out.push(n * 10));
                    return true;
                },
                (s, out) -> System.out.println("last " + out.push(100)));
        Gatherer<Integer, Void, Integer> stop = Gatherer.ofSequential(
                (s, n, out) -> {
                    out.push(n);
                    return n < 2;
                }, (s, out) -> out.push(-1));
        System.out.println(Stream.of(2, 3, 4).gather(emit.andThen(stop)).toList());
        System.out.println(Stream.of(1, 2, 3).gather(stop.andThen(running)).toList());

        Gatherer<Integer, int[], Integer> total = Gatherer.of(
                () -> new int[1], (s, n, out) -> { s[0] += n; return true; },
                (a, b) -> new int[]{a[0] + b[0]}, (s, out) -> out.push(s[0]));
        combine(plus.andThen(total));
        combine(total.andThen(plus));
        combine(total.andThen(total));
        combine(plus.andThen(plus));
    }
}
