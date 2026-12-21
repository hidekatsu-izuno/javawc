import jakarta.el.ELProcessor;
import java.util.Map;

public class ElIdentifierProbe {
    public static void main(String[] args) {
        ELProcessor el = new ELProcessor();
        el.defineBean("価格", 12);
        el.defineBean("not値", 4);
        el.defineBean("empty数", 2);
        el.defineBean("項目2", Map.of("単価", 3));
        System.out.println("sum " + el.eval("価格 + not値 + empty数"));
        System.out.println("property " + el.eval("項目2.単価 * 価格"));
        System.out.println("assignment " + el.eval("合計 = 価格 + 1; 合計"));
        System.out.println("keyword " + el.eval("not empty 項目2"));
    }
}
