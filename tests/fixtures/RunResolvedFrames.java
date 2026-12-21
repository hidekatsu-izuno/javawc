interface Marker {}
class Parent implements Marker {}
class Middle extends Parent {}
class First extends Middle {}
class Second extends Parent {}

public class RunResolvedFrames {
    public static void main(String[] args) {
        First[] a = {new First()};
        Second[] b = {new Second()};
        if (ThroughChain.choose(a[0], b[0], 0) != a[0] || ThroughChain.choose(a[0], b[0], 1) != b[0])
            throw new AssertionError();
        var one = new ResolvedFrames();
        var two = new ResolvedFrames();
        if (one.receiver(two, 0) != one || one.receiver(two, 1) != two
                || ResolvedFrames.asInterface(b[0], a[0], 0) != b[0]
                || ResolvedFrames.asInterface(b[0], a[0], 1) != a[0])
            throw new AssertionError();
        if (ResolvedFrames.choose(a[0], b[0], 0) != a[0] || ResolvedFrames.choose(a[0], b[0], 1) != b[0]
                || ResolvedFrames.chooseArray(b, a, 1) != b || ResolvedFrames.chooseArray(b, a, 0) != a)
            throw new AssertionError();
    }
}
