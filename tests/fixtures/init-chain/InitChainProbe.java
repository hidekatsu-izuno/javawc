import chain.Bases;

public class InitChainProbe {
    static class Passive extends Bases.Branch {
        static int counter;
    }
    static class Leaf extends Passive {
        static int next() { return ++counter; }
    }
    static class SideEffects extends Bases.Active implements Bases.ActiveDefault {
        static int read() { return Bases.order; }
    }
    static class FailedChild extends Bases.Failing {
        static int read() { return 0; }
    }

    public static int run(int n) {
        int sum = new Leaf().value();
        for (int i = 0; i < n; i++) sum += Leaf.next();
        sum += SideEffects.read() + SideEffects.read();
        try { FailedChild.read(); }
        catch (ExceptionInInitializerError error) { sum += 100; }
        try { FailedChild.read(); }
        catch (NoClassDefFoundError error) { sum += 1000; }
        return 1000 * sum + Bases.order;
    }

    public static void main(String[] args) {
        System.out.println(run(Integer.parseInt(args[0])));
    }
}
