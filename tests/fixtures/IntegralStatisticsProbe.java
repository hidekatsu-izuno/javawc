import java.util.IntSummaryStatistics;
import java.util.stream.IntStream;

public class IntegralStatisticsProbe {
    static class Twice extends IntSummaryStatistics {
        public void accept(int value) { super.accept(value * 2); }
    }

    public static void main(String[] args) {
        System.out.println(new IntSummaryStatistics(0, 8, -8, 99));
        IntSummaryStatistics stats = new IntSummaryStatistics(3, -20, -4, -30);
        stats.accept(-3);
        System.out.println(stats);
        stats.combine(IntStream.of(Integer.MIN_VALUE, Integer.MAX_VALUE).summaryStatistics());
        System.out.println(stats);
        Twice twice = new Twice();
        IntStream.of(-10, 1, 3).forEach(twice);
        System.out.println(twice);
        IntSummaryStatistics big = new IntSummaryStatistics(Long.MAX_VALUE, -2, 1, Long.MAX_VALUE);
        big.accept(1);
        System.out.println(big.getCount() + "/" + big.getSum() + "/" + big.getAverage());
        try {
            new IntSummaryStatistics(-1, 0, 1, 2);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        try {
            new IntSummaryStatistics(1, 1, -1, 2);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }
}
