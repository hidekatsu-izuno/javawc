import jakarta.el.ELException;
import jakarta.el.ELProcessor;

public class ElOperatorProbe {
    public static void main(String[] args) {
        ELProcessor processor = new ELProcessor();
        for (String expression : new String[]{
                "! not true", "!not false", "not !true", "!!true", "not not false",
                "1 == eq 1", "1 != ne 2", "2 < lt 3", "2 <= le 3", "3 > gt 2", "3 >= ge 2",
                "true && and false", "true || or false", "8 / div 2", "8 % mod 3",
                "2 lt 3 and 8 div 2 == 4", "true && ! not true"
        }) {
            try {
                System.out.println(expression + " -> " + processor.eval(expression));
            } catch (ELException ex) {
                System.out.println(expression + " -> " + ex.getClass().getSimpleName());
            }
        }
    }
}
