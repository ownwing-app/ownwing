package app.ownwing.adaptive

import app.cash.paparazzi.Paparazzi
import org.junit.Rule
import org.junit.Test

class LightShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = Shots.phone, theme = "android:Theme.Material.Light.NoActionBar", maxPercentDifference = 0.1)

    @Test fun tasks() = Shots.take(paparazzi, "tasks", Shots.paths.getValue("tasks"), false)
    @Test fun task() = Shots.take(paparazzi, "task", Shots.paths.getValue("task"), false)
    @Test fun taskNew() = Shots.take(paparazzi, "task_new", Shots.paths.getValue("task_new"), false)
    @Test fun settings() = Shots.take(paparazzi, "settings", Shots.paths.getValue("settings"), false)
    @Test fun overview() = Shots.take(paparazzi, "overview", Shots.paths.getValue("overview"), false)
    @Test fun plannerMonth() = Shots.take(paparazzi, "planner_month", Shots.paths.getValue("planner_month"), false)
    @Test fun plannerWeek() = Shots.take(paparazzi, "planner_week", Shots.paths.getValue("planner_week"), false)
    @Test fun fitnessToday() = Shots.take(paparazzi, "fitness_today", Shots.paths.getValue("fitness_today"), false)
}
