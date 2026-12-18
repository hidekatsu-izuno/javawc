import jakarta.validation.*;
import java.lang.annotation.*;
import java.util.*;

public class ValidationDynamicPropertyProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Reject.class)
    public @interface Display {
        String message() default "${validatedValue.title}:${validatedValue.count+1}:${validatedValue.ready?'Y':'N'}:${formatter.format('%02d',validatedValue.count)}";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Reject implements ConstraintValidator<Display,Object> {
        public boolean isValid(Object value, ConstraintValidatorContext ctx) {return false;}
    }
    public interface View {}
    public static class Item implements View {
        int calls;
        public String getTitle() {return "item";}
        public int getCount() {return ++calls;}
        public boolean isReady() {return true;}
    }
    public static class Special extends Item {
        public String getTitle() {return "special";}
    }
    public static class Other implements View {
        public String getTitle() {return "other";}
        public int getCount() {return 7;}
        public boolean isReady() {return false;}
    }
    public static class Missing implements View {}
    public static class Row {
        @Display View view;
        @Display(message="[${validatedValue.title}]") Object value;
        @Display(message="[${validatedValue.view.title}]") Row nested;
        public View getView() {return view;}
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        try (var f=Validation.buildDefaultValidatorFactory()) {
            var v=f.getValidator();
            var row=new Row();
            row.nested=row;
            for (View item : new View[]{new Item(),new Special(),new Other(),new Missing(),null}) {
                row.value=row.view=item;
                var rows = new ArrayList<String>();
                for (var failure : v.validate(row)) rows.add(failure.getPropertyPath()+"="+failure.getMessage());
                Collections.sort(rows);
                System.out.println(rows);
            }
        }
    }
}
