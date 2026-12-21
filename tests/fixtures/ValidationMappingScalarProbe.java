package example;

import jakarta.validation.*;
import jakarta.validation.constraints.*;
import java.math.BigDecimal;
import java.time.Instant;
import java.util.*;

public class ValidationMappingScalarProbe {
    public static class MinAny implements ConstraintValidator<Min,Object> {
        public boolean isValid(Object n, ConstraintValidatorContext ctx) { return false; }
    }
    public static class DigitsInt implements ConstraintValidator<Digits,Integer> {
        public boolean isValid(Integer n, ConstraintValidatorContext ctx) { return false; }
    }
    public static class PastAny implements ConstraintValidator<Past,Object> {
        public boolean isValid(Object n, ConstraintValidatorContext ctx) { return false; }
    }
    static class Row {
        @Min(2) int boxed = 3;
        @Min(2) Number number = 3;
        @Min(2) String text = "3";
        @Min(2) BigDecimal decimal = new BigDecimal("3.00");
        @Min(2) Object erased = 3;
        @Digits(integer=2,fraction=0) int custom = 3;
        @Digits(integer=2,fraction=0) long builtin = 3;
        @Past Date date = new Date(0);
        @Past Instant instant = Instant.EPOCH;
        @Past Object object = new Date(0);
    }
    public static void main(String[] args) {
        try (var f = Validation.buildDefaultValidatorFactory()) {
            var names = new ArrayList<String>();
            for (var v : f.getValidator().validate(new Row())) names.add(v.getPropertyPath().toString());
            Collections.sort(names);
            System.out.println(names);
        }
    }
}
