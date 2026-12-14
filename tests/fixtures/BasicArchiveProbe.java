import java.util.*;

public class BasicArchiveProbe {
    public static void main(String[] args) {
        int[] a = {3, 5, 9};
        int sum = 0;
        for (int n : a) sum += n;
        int[] copy = a.clone();
        System.arraycopy(a, 1, copy, 0, 2);
        System.out.println(copy[0] + "/" + sum / 3 + "/" + (-1L >>> sum));
        System.out.println("same".equals(new String("same")));
        long start = System.nanoTime();
        System.out.println(System.nanoTime() - start >= 0);
        System.out.println(13.125 % 1.5);
        String text = "x😀y";
        System.out.println(text.indexOf(0x1f600) + "/" + text.startsWith("x"));
        System.out.println(Integer.parseInt("-2147483648"));
        System.out.println(Integer.divideUnsigned(-1, sum));
        ArrayList<Integer> list = new ArrayList<>();
        list.add(sum);
        HashMap<Integer, Integer> map = new HashMap<>();
        map.put(sum, list.get(0));
        System.out.println(new StringBuilder().append(sum).length() + "/" + map.get(sum));
        System.out.println(Arrays.binarySearch(a, 5));
        System.out.println(Objects.requireNonNull(a) == a);
    }
}
