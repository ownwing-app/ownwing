package app.ownwing.adaptive

import app.cash.paparazzi.Paparazzi
import org.junit.Rule
import org.junit.Test

class DarkShotsTest {
    @get:Rule val paparazzi = Paparazzi(deviceConfig = Shots.phone, theme = "android:Theme.Material.NoActionBar", maxPercentDifference = 0.1)

    @Test fun tasks() = Shots.take(paparazzi, "tasks", Shots.paths.getValue("tasks"), true)
    @Test fun task() = Shots.take(paparazzi, "task", Shots.paths.getValue("task"), true)
    @Test fun taskNew() = Shots.take(paparazzi, "task_new", Shots.paths.getValue("task_new"), true)
    @Test fun settings() = Shots.take(paparazzi, "settings", Shots.paths.getValue("settings"), true)
    @Test fun overview() = Shots.take(paparazzi, "overview", Shots.paths.getValue("overview"), true)
    @Test fun plannerMonth() = Shots.take(paparazzi, "planner_month", Shots.paths.getValue("planner_month"), true)
    @Test fun plannerWeek() = Shots.take(paparazzi, "planner_week", Shots.paths.getValue("planner_week"), true)
    @Test fun fitnessToday() = Shots.take(paparazzi, "fitness_today", Shots.paths.getValue("fitness_today"), true)
}
