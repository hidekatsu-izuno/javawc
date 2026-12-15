public class NullParameterProbe {
    final int[] values;
    volatile int[] changing;
    int[] mutable;
    static int calls;

    NullParameterProbe(int[] a) {
        values = changing = mutable = a;
    }

    private static int sum(long bias, NullParameterProbe box, double unused, int[] extra) {
        return (int) bias + box.values.length + extra.length;
    }

    private static int mixed(int[] a) {
        return a.length;
    }

    private static int reassigned(int[] a, boolean clear) {
        if (clear) a = null;
        return a.length;
    }

    private static double effect() {
        calls++;
        return 1.0;
    }

    private static int guarded(NullParameterProbe box, int[] a) {
        if (box == null || a == null) return -1;
        return sum(5L, box, effect(), a);
    }

    int repeated() {
        return values.length + values[0] + values.length;
    }

    int replace() {
        int n = mutable.length;
        mutable = null;
        return n + mutable.length;
    }

    int change() {
        int n = changing.length;
        changing = null;
        return n + changing.length;
    }

    static int switched(NullParameterProbe a, NullParameterProbe b) {
        int n = a.values.length;
        a = b;
        return n + a.values.length;
    }

    public static void main(String[] args) {
        int[] a = {42, 9};
        NullParameterProbe box = new NullParameterProbe(a);
        NullParameterProbe empty = new NullParameterProbe(null);
        System.out.println(guarded(box, a));
        System.out.println(guarded(box, null));
        System.out.println(guarded(null, a));
        System.out.println(calls);
        System.out.println(box.repeated());
        System.out.println(mixed(new int[3]));
        System.out.println(reassigned(new int[4], false));
        try { System.out.println(mixed(null)); }
        catch (NullPointerException e) { System.out.println("mixed"); }
        try { System.out.println(reassigned(new int[2], true)); }
        catch (NullPointerException e) { System.out.println("reassigned"); }
        try { System.out.println(empty.repeated()); }
        catch (NullPointerException e) { System.out.println("empty"); }
        try { System.out.println(switched(box, empty)); }
        catch (NullPointerException e) { System.out.println("switched"); }
        try { System.out.println(box.replace()); }
        catch (NullPointerException e) { System.out.println("replace"); }
        try { System.out.println(box.change()); }
        catch (NullPointerException e) { System.out.println("volatile"); }
    }
}
