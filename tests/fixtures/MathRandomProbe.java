public class MathRandomProbe {
    public static void main(String[] args) {
        double first = Math.random();
        double other = StrictMath.random();
        boolean changed = false, strictChanged = false;
        for (int i = 0; i < 1024; i++) {
            double a = Math.random(), b = StrictMath.random();
            if (!(0.0 <= a && a < 1.0 && 0.0 <= b && b < 1.0)) {
                throw new AssertionError();
            }
            changed |= first != a;
            strictChanged |= other != b;
        }
        System.out.println(changed + "/" + strictChanged);
    }
}
