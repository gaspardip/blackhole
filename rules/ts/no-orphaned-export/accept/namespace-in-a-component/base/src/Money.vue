<script setup lang="ts">
import * as money from "./price";

defineProps<{ part: keyof typeof money }>();
</script>

<template>{{ money[part] }}</template>
