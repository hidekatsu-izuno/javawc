public class RunGenerated {
    public static void main(String[] args) {
        System.out.println(GeneratedMath.typed(255));
        System.out.println(GeneratedMath.lowBit(42));
        System.out.println(GeneratedMath.lowBit(-3));
        System.out.println(GeneratedMath.primitiveArray(65534));
        System.out.println(GeneratedMath.matrix(7));
        System.out.println(GeneratedMath.allocations(4));
        System.out.println(GeneratedMath.members());
        System.out.println(GeneratedMath.calls(-1234));
        System.out.println(GeneratedMath.identity(java.util.List.of("generic")).get(0));
        System.out.println(GeneratedMath.calculate(5000000000L, 7));
        System.out.println(GeneratedMath.wide(77));
        System.out.println(GeneratedMath.twice(3.25));
        System.out.println(GeneratedMath.array(new int[]{9, 8}));
        var instance = new GeneratedMath(123L);
        System.out.println(instance.self() == instance);
        System.out.println(GeneratedMath.create());
        System.out.println(GeneratedMath.constants());
        System.out.println(GeneratedMath.text());
        System.out.println(GeneratedMath.call());
        System.out.println(GeneratedMath.format(2048));
        System.out.println(GeneratedMath.largePool());
        System.out.println(GeneratedMath.absolute(-5));
        System.out.println(GeneratedMath.absolute(5));
        System.out.println(GeneratedMath.sum(10));
        System.out.println(GeneratedMath.sum(0));
        System.out.println(GeneratedMath.select(4));
        System.out.println(GeneratedMath.select(0));
        System.out.println(GeneratedMath.selectLong(1));
        System.out.println(GeneratedMath.selectLong(0));
        System.out.println(GeneratedMath.countdown(4));
        System.out.println(GeneratedMath.either(1, 1));
        System.out.println(GeneratedMath.either(-3, 1));
        System.out.println(GeneratedMath.either(3, 1));
        System.out.println(GeneratedMath.divide(18, 2));
        System.out.println(GeneratedMath.divide(18, 0));
        System.out.println(GeneratedMath.guard(new int[]{14}));
        System.out.println(GeneratedMath.guard(null));
        System.out.println(GeneratedMath.guard(new int[0]));
        for (int key : new int[]{Integer.MIN_VALUE, -1000, -2, -1, 0, 1, 2, 3, 7, 8, 10, Integer.MAX_VALUE}) {
            System.out.println(GeneratedMath.dense(key));
            System.out.println(GeneratedMath.bounded(key));
            System.out.println(GeneratedMath.sparse(key));
        }
        System.out.println(GeneratedMath.emptySwitch(17));
        System.out.println(GeneratedMath.repeat(3));
        System.out.println(GeneratedMath.repeat(5));
        GeneratedMath.unused();
    }
}
