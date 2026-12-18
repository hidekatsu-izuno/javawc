package example;
import jakarta.validation.*;
import jakarta.validation.constraints.NotNull;
import java.util.*;

public class ValidationMappingContainerProbe {
    public interface Later {}
    public static class Child {
        @NotNull(groups=Later.class) String id;
    }
    public static class Order {
        Map<String,List<Integer>> items = new HashMap<>();
        Child child = new Child();
        String code = "wrong";
        public List<String> update(List<String> names) {throw new AssertionError();}
    }
    static void report(Set<? extends ConstraintViolation<?>> violations) {
        var rows = new ArrayList<String>();
        for (var item : violations) {
            rows.add(item.getPropertyPath()+" "+item.getConstraintDescriptor().getAnnotation().annotationType().getSimpleName());
        }
        Collections.sort(rows);
        System.out.println(rows);
    }
    static void check(Validator validator) throws Exception {
        var info = validator.getConstraintsForClass(Order.class).getConstraintsForProperty("items");
        System.out.println(info == null ? 0 : info.getConstrainedContainerElementTypes().size());
        var order = new Order();
        order.items.put("", List.of(1,0));
        report(validator.validate(order));
        order.items.clear();
        order.child.id = "item";
        report(validator.validate(order));
        order.code = "abc";
        report(validator.validate(order));
        var v = validator.forExecutables();
        var m = Order.class.getMethod("update", List.class);
        report(v.validateParameters(order,m,new Object[]{List.of("")}));
        report(v.validateReturnValue(order,m,Collections.singletonList(null)));
    }
    public static void main(String[] args) throws Exception {
        try (var f=Validation.buildDefaultValidatorFactory();
             var g=Validation.byDefaultProvider().configure().ignoreXmlConfiguration().buildValidatorFactory()) {
            check(f.getValidator());
            check(g.getValidator());
        }
    }
}
