import jakarta.validation.*;
import java.lang.annotation.*;
import java.util.*;

public class ValidationIndexedPropertyProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=Reject.class)
    public @interface Display {
        String message();
        int slot() default 0;
        String key() default "";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Reject implements ConstraintValidator<Display,Object> {
        public boolean isValid(Object value, ConstraintValidatorContext ctx) {return false;}
    }
    public static class Item {
        public String getTitle() {return "title";}
    }
    public static class Row {
        @Display(message="${validatedValue.name}:${validatedValue['x.y']}:${validatedValue[\"name\"]}:${validatedValue.missing}:${validatedValue.child.title}")
        Map<String,Object> map = new HashMap<>();
        @Display(message="${validatedValue[0].title}:${validatedValue[1]}:${validatedValue[4]}:${validatedValue[-1]}")
        List<Item> list = Arrays.asList(new Item(),null);
        @Display(message="${validatedValue[0]}:${validatedValue[1]}:${validatedValue[2]}")
        String[] array = {"first","next"};
        @Display(message="${validatedValue[0]}:${validatedValue[1]}")
        Object[] covariant = array;
        @Display(message="${validatedValue[0]+1}:${validatedValue[1] == 2 ? 'yes':'no'}:${formatter.format('%02d',validatedValue[1])}")
        int[] numbers = {10,2};
        @Display(message="[${validatedValue.data['name']}] [${validatedValue.data.child.title}]")
        Row nested;
        @Display(message="${validatedValue.items[0].title}:${validatedValue.items[3]}:${validatedValue.bytes[1]}:${validatedValue.bytes[-1]}:${validatedValue.keys[1]}")
        Object erased = map;
        @Display(slot=1,key="x.y",message="${validatedValue[key]}:${validatedValue.keys[slot]}:${validatedValue.keys[1]}:${validatedValue.keys[4294967297]}:${formatter.format('%s',validatedValue['a,b'])}")
        Map<String,Object> attributes=map;
        @Display(slot=1,message="${validatedValue[slot]+10}:${validatedValue[slot]==2?'yes':'no'}:${formatter.format('%03d',validatedValue[slot])}")
        int[] positions=numbers;
        public Map<String,Object> getData() {return map;}
    }
    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        try (var f=Validation.buildDefaultValidatorFactory()) {
            var v=f.getValidator();
            var row=new Row();
            row.nested=row;
            row.map.put("name","Alice");
            row.map.put("x.y","dot");
            row.map.put("child",new Item());
            row.map.put("items",row.list);
            row.map.put("bytes",new byte[]{0,-11});
            Map<Object,String> keys = new HashMap<>();
            keys.put(1,"int");
            keys.put(1L,"long");
            keys.put(4294967297L,"large");
            row.map.put("keys",keys);
            row.map.put("a,b","comma");
            var rows = new ArrayList<String>();
            for (var failure : v.validate(row)) rows.add(failure.getPropertyPath()+"="+failure.getMessage());
            Collections.sort(rows);
            for(var s:rows) System.out.println(s);
        }
    }
}
